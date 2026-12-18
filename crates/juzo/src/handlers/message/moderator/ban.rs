use core::fmt::Write;

use chrono::{Timelike, Utc};
use juzo_core::{
    application::{ParseTgLink, UserIndex, UserModel},
    common::{
        emojis::{smail_cross, smail_pensil, smail_tick},
        inflection::Case,
        tools::time::add_datetime,
    },
    domain::{AttachResult, TimeFormatted},
    filters::member_event::member_state,
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::{
    methods::{
        BanChatMember, BanChatSenderChat, GetChatMember, SendMessage, UnbanChatMember,
        UnbanChatSenderChat,
    },
    types::{ChatMemberLeft, ReplyParameters, User},
};

use super::super::*;

pub async fn yes(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(arch): Extension<AttachResult>, // не спрашивайте почему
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

    // Из-за него пришлось делать новый формат и перепридумывать велосипед парсинга аргии
    // Из-за него появилась идея парсить комбинированные аргию,
    // просто убрав абстракцию search_user(user_line: &'a str) и сделав парсинг ссылок прямо тут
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
        .check::<9>(ModuleAccess::CustomM(&message, chat_ids))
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
            "{0} Уберите дубликаты периода бана, тогда мы сможем исполнить мечту <a \
             href='{1}'>{2}</a>.",
            smail_pensil(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    }

    let member = bot
        .send(GetChatMember::new(chat_ids, user.ids))
        .await
        .unwrap_or_else(|_| {
            ChatMemberLeft::new(User::new(392851555, false, "Hello, Juzo Code")).into()
        });

    let to_return = member_state(&member) == 1;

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
                to_return,
                rank
            )
            SELECT
                {user.ids},
                {chat_ids},
                true,
                {iam.ids},
                {sms_ids},
                {comment},
                {now_ts},
                {until},
                {to_return},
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

    let tg_ban = if user.ids.0 < 0 {
        bot.send(BanChatSenderChat::new(chat_ids, user.ids))
            .await
            .unwrap_or_default()
    } else {
        bot.send(BanChatMember::new(chat_ids, user.ids))
            .await
            .unwrap_or_default()
    };

    let mut text = if until == 0 {
        format!(
            "🔴 <a href='{0}'>{1}</a> получает бан навсегда",
            user.link(),
            user.full_name(),
        )
    } else {
        format!(
            "🔴 <a href='{0}'>{1}</a> получает бан на {2}",
            user.link(),
            user.full_name(),
            TimeFormatted::<Utc>::new(until)
                .until_at(now_ts)
                .case(Case::Vin),
        )
    };

    let _ = if !tg_ban {
        writeln!(
            text,
            ", <b>без тг-бана</b>.<blockquote expandable><b>Модератор: </b><a href='{0}'>{1}</a>",
            iam.link(),
            iam.full_name()
        )
    } else {
        writeln!(
            text,
            ".<blockquote expandable><b>Модератор: </b><a href='{0}'>{1}</a>",
            iam.link(),
            iam.full_name()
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
            "{0} <a href='{1}'>{2}</a> забaнен",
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

pub async fn no(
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
    let args = result.args::<1>(text);
    let chat_ids = arch.chat_ids.0;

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
        .check::<10>(ModuleAccess::CustomM(&message, chat_ids))
        .await
    else {
        return Ok(());
    };

    let member = bot
        .send(GetChatMember::new(chat_ids, user.ids))
        .await
        .unwrap_or_else(|_| {
            ChatMemberLeft::new(User::new(392851555, false, "Hello, Juzo Code")).into()
        });

    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;
    let state = member_state(&member) == 1;
    let is_private = message
        .chat()
        .title()
        .is_none();

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            WITH target AS (
                SELECT (
                    moder_ids = {my_ids}
                    OR rank <= COALESCE((
                        SELECT rank FROM c4
                        WHERE user_ids = {my_ids}
                            AND chat_ids = {chat_ids}
                    ), 0)
                ) AS can
                FROM c8
                WHERE user_ids = {user.ids}
                    AND chat_ids = {chat_ids}
                    AND is_ban
            ),
            deleted AS (
                DELETE FROM c8
                WHERE user_ids = {user.ids}
                    AND chat_ids = {chat_ids}
                    AND is_ban
                    AND (SELECT can FROM target)
                RETURNING 1
            )
            SELECT CASE
                WHEN EXISTS (SELECT 1 FROM deleted) THEN 1
                WHEN EXISTS (SELECT 1 FROM target) THEN 0
                ELSE 2
            END AS affected
        "#
        ))
        .await
    else {
        return Ok(());
    };

    let affected = row
        .try_get_by_index::<i32>(0)
        .unwrap_or(0);

    if affected == 0 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Чтобы разбанить <a href='{1}'>{2}</a>, вашего ранга не хватает.",
            smail_pensil(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    }

    match (affected, state) {
        (1, false) => {
            if user.ids.0 < 0 {
                bot.send(UnbanChatSenderChat::new(chat_ids, user.ids.0))
                    .await?;
            } else {
                bot.send(UnbanChatMember::new(chat_ids, user.ids.0).only_if_banned(true))
                    .await?;
            }

            if is_private {
                bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                    "{0} <a href='{1}'>{2}</a> разбанен",
                    smail_tick(true),
                    user.link(),
                    user.full_name(),
                )))
                .await?;
            }

            bot.send(
                JuzoAnswer::<SendMessage>::to(&message)
                    .text(format!(
                        "{0} <a href='{1}'>{2}</a> разбанен. Теперь можно добавить его в чат или \
                         <b>снова забанить</b> =)",
                        smail_tick(true),
                        user.link(),
                        user.full_name(),
                    ))
                    .chat_id(chat_ids)
                    .business_connection_id_option::<&str>(None)
                    .reply_parameters_option::<ReplyParameters>(None),
            )
            .await?;
        }
        (1, true) => {
            if is_private {
                bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                    "{0} <a href='{1}'>{2}</a> исключён из бан-листа",
                    smail_tick(true),
                    user.link(),
                    user.full_name(),
                )))
                .await?;
            }

            bot.send(
                JuzoAnswer::<SendMessage>::to(&message)
                    .text(format!(
                        "🗓 <a href='{0}'>{1}</a> исключён из бан-листа, но он уже находится в чате",
                        user.link(),
                        user.full_name(),
                    ))
                    .chat_id(chat_ids)
                    .business_connection_id_option::<&str>(None)
                    .reply_parameters_option::<ReplyParameters>(None),
            )
            .await?;
        }
        (_, true) => {
            bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                "{0} <a href='{1}'>{2}</a> не забанен и уже находится в чате.",
                smail_pensil(true),
                user.link(),
                user.full_name(),
            )))
            .await?;
        }
        _ => {
            if user.ids.0 < 0 {
                bot.send(UnbanChatSenderChat::new(chat_ids, user.ids.0))
                    .await?;
            } else {
                bot.send(UnbanChatMember::new(chat_ids, user.ids.0).only_if_banned(true))
                    .await?;
            };

            bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                "{0} <a href='{1}'>{2}</a> не забанен.\n<blockquote>Но было выполнено вынесение \
                 из черного списка в Телеграм</blockquote>",
                smail_pensil(true),
                user.link(),
                user.full_name(),
            )))
            .await?;
        }
    }

    Ok(())
}
