use core::fmt::Write;

use chrono::{Timelike, Utc};
use juzo_core::{
    application::{ParseTgLink, UserIndex, UserModel},
    common::{
        emojis::{smail_cross, smail_pensil},
        inflection::Case,
        tools::time::add_datetime,
    },
    db::chat::prelude::ChatBlock,
    domain::{AttachResult, TimeFormatted},
};
use sea_orm::{ConnectionTrait, EntityTrait, raw_sql};
use telers::{methods::SendMessage, types::ReplyParameters};

// use telers::methods::RestrictChatMember;
use super::super::*;

pub async fn yes(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(arch): Extension<AttachResult>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    let user_ind = UserIndex::new(&bot, &db);
    let module = ModuleChecker::new(&bot, &db);

    // SAFETY: The Command filter will not allow processing of a "None" value.
    let text = unsafe {
        message
            .text()
            .or_else(|| message.caption())
            .unwrap_unchecked()
    };
    let args = result.args::<11>(text);
    let comment = &text[result.first_line];
    let chat_ids = arch.chat_ids.0;

    let (system, user): (&str, UserModel) = match args {
        ArgsResult::Some(args, len) => {
            let last = args[len - 1];

            if let Some(link) = ParseTgLink::new(&text[last]) {
                let Ok(found_user) = user_ind
                    .fetch_user(link)
                    .await
                else {
                    return Ok(());
                };
                (&text[args[0].start..last.start], found_user)
            } else {
                let Some(r) = message
                    .reply_to_message()
                    .filter(|r| {
                        Some(r.message_id()) != message.message_thread_id()
                            && !r
                                .is_automatic_forward()
                                .unwrap_or(false)
                    })
                else {
                    return Ok(());
                };
                // SAFETY: TBA will never return None in message.from().
                (&text[args[0].start..last.end], unsafe {
                    r.from()
                        .unwrap_unchecked()
                        .into()
                })
            }
        }
        ArgsResult::None => {
            let Some(r) = message
                .reply_to_message()
                .filter(|r| {
                    Some(r.message_id()) != message.message_thread_id()
                        && !r
                            .is_automatic_forward()
                            .unwrap_or(false)
                })
            else {
                return Ok(());
            };
            // SAFETY: TBA will never return None in message.from().
            ("навсегда", unsafe {
                r.from()
                    .unwrap_unchecked()
                    .into()
            })
        }
        ArgsResult::Unk => return Ok(()),
    };

    // SAFETY: TBA will never return None in message.from().
    let iam: UserModel = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .into();

    if iam.ids == user.ids {
        return Ok(());
    }

    let true = module
        .check::<19>(ModuleAccess::CustomM(&message, chat_ids))
        .await
    else {
        return Ok(());
    };

    if comment
        .chars()
        .nth(128)
        .is_some()
    {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Длина текста превышает 128 символов.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    }

    let sms_ids = message.message_id();
    // SAFETY: ¯\_(ツ)_/¯
    let now = unsafe {
        Utc::now()
            .with_nanosecond(0)
            .unwrap_unchecked()
    };

    let Some(delta) = add_datetime(now, system) else {
        return Ok(());
    };

    let now_ts = now.timestamp();
    let until = delta.timestamp();

    if until == 1 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Уберите дубликаты периода мута, тогда мы сможем исполнить мечту <a \
             href='{1}'>{2}</a>.",
            smail_pensil(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    }

    let Ok(Some(_)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            INSERT INTO c8 (
                user_ids,
                chat_ids,
                is_ban,
                moder_ids,
                sms_ids,
                reason,
                added,
                removed,
                rank
            )
            SELECT
                {user.ids},
                {chat_ids},
                false,
                {iam.ids},
                {sms_ids},
                {comment},
                {now_ts},
                {until},
                me.rank
            FROM c4 AS me
            WHERE me.user_ids = {iam.ids}
                AND me.chat_ids = {chat_ids}
                AND me.rank > COALESCE(
                    (
                        SELECT target.rank
                        FROM c4 AS target
                        WHERE target.chat_ids = me.chat_ids
                            AND target.user_ids = {user.ids}
                    ),
                    0
                )
            ON CONFLICT (user_ids, chat_ids, is_ban) DO UPDATE SET
                moder_ids = EXCLUDED.moder_ids,
                sms_ids = EXCLUDED.sms_ids,
                reason = EXCLUDED.reason,
                added = EXCLUDED.added,
                removed = EXCLUDED.removed,
                rank = EXCLUDED.rank
            WHERE c8.rank <= EXCLUDED.rank
            RETURNING removed;
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Ваш ранг либо недостаточен, либо его вовсе не хватает.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    };

    let mut text = if until == 0 {
        format!(
            "🔴 <a href='{0}'>{1}</a> получает бан навсегда.<blockquote expandable><b>Модератор: \
             </b><a href='{2}'>{3}</a>",
            user.link(),
            user.full_name(),
            iam.link(),
            iam.full_name(),
        )
    } else {
        format!(
            "🔴 <a href='{0}'>{1}</a> получает бан на {2}.<blockquote expandable><b>Модератор: \
             </b><a href='{3}'>{4}</a>",
            user.link(),
            user.full_name(),
            TimeFormatted::<Utc>::new(until)
                .until_at(now_ts)
                .case(Case::Vin),
            iam.link(),
            iam.full_name(),
        )
    };

    if !comment.is_empty() {
        let _ = writeln!(text, "<b>Причина: </b>{comment}</blockquote>");
    } else {
        text.push_str("</blockquote>");
    }

    if message
        .chat()
        .title()
        .is_none()
    {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <a href='{1}'>{2}</a> замьютин",
            smail_cross(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
    }

    bot.send(
        JuzoAnswer::<SendMessage>::to(&message)
            .text(text)
            .chat_id(chat_ids)
            .business_connection_id_option::<&str>(None)
            .reply_parameters_option::<ReplyParameters>(None),
    )
    .await?;

    Ok(())
}

pub async fn _no(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    let user_ind = UserIndex::new(&bot, &db);
    let module = ModuleChecker::new(&bot, &db);

    // SAFETY: The Command filter will not allow processing of a "None" value.
    let text = unsafe {
        message
            .text()
            .or_else(|| message.caption())
            .unwrap_unchecked()
    };
    let args = result.args::<1>(text);

    let user: UserModel = match args {
        ArgsResult::Some([a1], ..) => {
            let Ok(found_user) = user_ind
                .search_user(&text[a1])
                .await
            else {
                return Ok(());
            };
            found_user
        }
        // SAFETY: TBA will never return None in message.from().
        ArgsResult::None => unsafe {
            if let Some(r) = message
                .reply_to_message()
                .filter(|r| {
                    Some(r.message_id()) != message.message_thread_id()
                        && !r
                            .is_automatic_forward()
                            .unwrap_or(false)
                })
            {
                r.from()
                    .unwrap_unchecked()
                    .into()
            } else {
                return Ok(());
            }
        },
        ArgsResult::Unk => return Ok(()),
    };

    let true = module
        .check::<20>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    let chat_ids = message.chat().id();

    let _res = ChatBlock::delete_by_id((user.ids, chat_ids.into(), false))
        .exec(&db)
        .await;

    Ok(())
}
