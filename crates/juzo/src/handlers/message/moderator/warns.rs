use core::fmt::Write;

use jiff::Timestamp;
use juzo_core::{
    application::{ParseTgLink, UserIndex, UserModel},
    common::{
        emojis::{smail_pensil, smail_tick},
        inflection::{Case, plur_deleted_o, plur_warn},
        tools::time::add_datetime,
    },
    domain::Elapsed,
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::methods::SendMessage;

use super::super::*;

pub async fn add(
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
    let args = result.args::<11>(text);
    let comment = &text[result.first_line];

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
                unsafe { (text.get_unchecked(args[0].start..last.start), found_user) }
            } else {
                let Some(r) = message
                    .reply_to_message()
                    .filter(|r| {
                        !matches!(r, Message::ForumTopicCreated(_))
                            && !r
                                .is_automatic_forward()
                                .unwrap_or(false)
                    })
                else {
                    return Ok(());
                };
                unsafe {
                    (
                        text.get_unchecked(args[0].start..last.end),
                        // SAFETY: TBA will never return None in message.from().
                        r.from()
                            .unwrap_unchecked()
                            .into(),
                    )
                }
            }
        }
        ArgsResult::None => {
            let Some(r) = message
                .reply_to_message()
                .filter(|r| {
                    !matches!(r, Message::ForumTopicCreated(_))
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
        .check::<14>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    if comment
        .chars()
        .nth(64)
        .is_some()
    {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Длина текста превышает 64 символов.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    }
    let chat_ids = message.chat().id();
    let now_ts = Timestamp::now().as_second();
    // SAFETY: ¯\_(ツ)_/¯
    let now = unsafe { Timestamp::from_second(now_ts).unwrap_unchecked() };

    let Some(delta) = add_datetime(now, system) else {
        return Ok(());
    };

    let until = delta.as_second();

    if until == 1 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Уберите дубликаты периода варна, тогда мы сможем исполнить мечту <a \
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
            WITH ranks AS (
                SELECT COALESCE(me.rank, 0) AS rank
                FROM c4 AS me
                LEFT JOIN c4 AS target
                    ON target.user_ids = {user.ids}
                AND target.chat_ids = {chat_ids}
                WHERE me.user_ids = {iam.ids}
                AND me.chat_ids = {chat_ids}
                AND COALESCE(me.rank, 0) > COALESCE(target.rank, 0)
            ),
            updated AS (
                UPDATE c9 AS c
                SET
                    moder_ids = {iam.ids},
                    reason = {comment},
                    removed = {until},
                    rank = r.rank
                FROM ranks AS r
                WHERE c.ctid = (
                    SELECT ctid
                    FROM c9
                    WHERE user_ids = {user.ids}
                    AND chat_ids = {chat_ids}
                    AND removed > 0
                    AND removed <= EXTRACT(EPOCH FROM NOW())::bigint
                    ORDER BY removed
                    LIMIT 1
                )
                RETURNING 1
            )
            INSERT INTO c9 (
                user_ids,
                chat_ids,
                moder_ids,
                reason,
                removed,
                rank
            )
            SELECT
                {user.ids},
                {chat_ids},
                {iam.ids},
                {comment},
                {until},
                rank
            FROM ranks
            WHERE NOT EXISTS (SELECT 1 FROM updated)
            RETURNING 1;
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
            "🔴 <a href='{0}'>{1}</a> получает предупреждение \n<b>* Снимется \
             никогда.</b><blockquote expandable><b>Модератор: </b><a href='{2}'>{3}</a>",
            user.link(),
            user.full_name(),
            iam.link(),
            iam.full_name(),
        )
    } else {
        format!(
            "🔴 <a href='{0}'>{1}</a> получает предупреждение \n<b>* До снятия \
             {2}.</b><blockquote expandable><b>Модератор: </b><a href='{3}'>{4}</a>",
            user.link(),
            user.full_name(),
            Elapsed::until_at(until, now_ts).case(Case::Vin),
            iam.link(),
            iam.full_name(),
        )
    };

    if !comment.is_empty() {
        let _ = write!(text, "<b>Причина: </b>{comment}</blockquote>");
    } else {
        text.push_str("</blockquote>");
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    Ok(())
}

pub async fn delete(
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
    let args = result.args::<2>(text);

    let (value, user): (u8, UserModel) = match args {
        ArgsResult::Some([a1, a2], 2) => {
            let Ok(value) = text[a1].parse() else {
                return Ok(());
            };
            let Ok(found_user) = user_ind
                .search_user(&text[a2])
                .await
            else {
                return Ok(());
            };
            (value, found_user)
        }
        ArgsResult::Some([a1, ..], 1) => unsafe {
            if let Some(link) = ParseTgLink::new(&text[a1]) {
                let Ok(found_user) = user_ind
                    .fetch_user(link)
                    .await
                else {
                    return Ok(());
                };
                (1, found_user)
            } else if !a1.is_empty() {
                let found_user = if let Some(r) = message
                    .reply_to_message()
                    .filter(|r| {
                        !matches!(r, Message::ForumTopicCreated(_))
                            && !r
                                .is_automatic_forward()
                                .unwrap_or(false)
                    }) {
                    // SAFETY: TBA will never return None in message.from().
                    r.from()
                        .unwrap_unchecked()
                        .into()
                } else if message
                    .business_connection_id()
                    .is_some()
                {
                    message.chat().into()
                } else {
                    return Ok(());
                };
                (1, found_user)
            } else {
                return Ok(());
            }
        },
        // SAFETY: TBA will never return None in message.from().
        ArgsResult::None => unsafe {
            let found_user = if let Some(r) = message
                .reply_to_message()
                .filter(|r| {
                    !matches!(r, Message::ForumTopicCreated(_))
                        && !r
                            .is_automatic_forward()
                            .unwrap_or(false)
                }) {
                r.from()
                    .unwrap_unchecked()
                    .into()
            } else if message
                .business_connection_id()
                .is_some()
            {
                message.chat().into()
            } else {
                return Ok(());
            };
            (1, found_user)
        },
        _ => return Ok(()),
    };

    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    if my_ids == user.ids.0 {
        return Ok(());
    }

    let true = module
        .check::<15>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    let chat_ids = message.chat().id();

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            WITH target AS (
                SELECT
                    c9.ctid,
                    c9.rank,
                    coalesce(c4.rank, 0) AS my_rank
                FROM c9
                LEFT JOIN c4
                ON c4.user_ids = {my_ids}
                AND c4.chat_ids = {chat_ids}
                WHERE c9.user_ids = {user.ids}
                AND c9.chat_ids = {chat_ids}
            ),
            deleted AS (
                DELETE FROM c9
                WHERE ctid IN (
                    SELECT ctid
                    FROM target
                    WHERE my_rank >= rank
                    ORDER BY ctid
                    LIMIT NULLIF({value}, 1)
                )
                RETURNING 1
            )
            SELECT (SELECT count(*) FROM deleted) AS affected;
            "#
        ))
        .await
    else {
        return Ok(());
    };

    // Формально, каким образом может быть удаленный -1 варн?
    let affected = row
        .try_get_by_index::<i32>(0)
        .unwrap_or(0) as u32;

    if affected == 0 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} У <a href='{1}'>{2}</a> нету предупреждений.",
            smail_pensil(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
        "{0} <a href='{1}'>{2}</a> {3} {4}",
        smail_tick(true),
        user.link(),
        user.full_name(),
        plur_deleted_o(affected),
        plur_warn(affected),
    )))
    .await?;

    Ok(())
}
