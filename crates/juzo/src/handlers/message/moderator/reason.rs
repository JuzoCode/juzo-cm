use core::fmt::Write;

use chrono::{DateTime, Local, TimeZone, Utc};
use juzo_core::{
    application::{UserIndex, UserModel},
    common::emojis::smail_pensil,
    domain::{AttachResult, TimeFormatted, pluralize::Case},
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::{
    methods::{SendMessage, SendRichMessage},
    types::InputRichMessage,
};

use super::super::*;

pub async fn info(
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
    let chat_ids = arch.chat_ids;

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
                (
                    r.from()
                        .unwrap_unchecked(),
                    r.sender_chat(),
                )
                    .into()
            } else {
                return Ok(());
            }
        },
        ArgsResult::Unk => return Ok(()),
    };

    let true = module
        .check::<12>(ModuleAccess::CustomM(&message, chat_ids.0))
        .await
    else {
        return Ok(());
    };

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            SELECT
                a3.reason,
                c8.reason,
                c8.removed,
                c8.added,
                c8.sms_ids,
                c8.rank,
                COALESCE(
                    'https://t.me/' || u.username,
                    'tg://openmessage/user_id=' || c8.moder_ids::text
                ),
                u.full_name
            FROM (SELECT {user.ids} AS user_ids) AS p
            LEFT JOIN c8
                ON c8.user_ids = p.user_ids
                AND c8.chat_ids = {chat_ids}
                AND c8.is_ban
                AND (c8.removed = 0 OR c8.removed > EXTRACT(EPOCH FROM NOW())::bigint)
            LEFT JOIN a3
                ON a3.user_ids = p.user_ids
                AND a3.function = 2
            LEFT JOIN u
                ON u.user_ids = c8.moder_ids
            WHERE c8.user_ids IS NOT NULL
                OR a3.user_ids IS NOT NULL
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} У <a href='{1}'>{2}</a> не найдено блокировок в Джузо.",
            smail_pensil(true),
            user.link(),
            user.full_name()
        )))
        .await?;
        return Ok(());
    };

    let (spam_reason, ban_reason) = unsafe {
        (
            row.try_get_by_index::<Option<String>>(0)
                .unwrap_unchecked(),
            row.try_get_by_index::<Option<String>>(1)
                .unwrap_unchecked(),
        )
    };

    let mut text = format!(
        "🗓 <b>Список наказаний <a href='{0}'>{1}</a>.</b>",
        user.link(),
        user.full_name()
    );

    if let Some(reason) = spam_reason {
        if reason.is_empty() {
            text.push_str("<br>* Находится в базе <b>«Джузо-антиспам»</b>");
        } else {
            let _ = write!(
                text,
                "<br>* Находится в базе <b>«Джузо-антиспам»</b>, c причиной: <i>{reason}</i>"
            );
        }
    }

    if let Some(reason) = ban_reason {
        // SAFETY: ban_reason = Some(...) guarantees that Some(...)
        let (removed, added, sms_ids) = unsafe {
            (
                row.try_get_by_index::<i64>(2)
                    .unwrap_unchecked(),
                DateTime::<Utc>::from_timestamp(
                    row.try_get_by_index::<i64>(3)
                        .unwrap_unchecked(),
                    0,
                )
                .unwrap_unchecked(),
                row.try_get_by_index::<i64>(4)
                    .unwrap_unchecked(),
            )
        };

        let _ = if removed == 0 {
            // SAFETY: ban_reason = Some(...) guarantees that Some(...)
            unsafe {
                write!(
                    text,
                    "<br><br><b>❗️ Забанен <tg-button type='url' style='danger' \
                     url='https://t.me/c/{0}/{sms_ids}'>навсегда</tg-button> \
                     ({1})</b><blockquote expandable><b>Модератор: </b><a \
                     href='{2}'>{3}</a><br><b>Когда: </b>{4}",
                    chat_ids.some(),
                    row.try_get_by_index::<i16>(5)
                        .unwrap_unchecked(),
                    row.try_get_by_index::<String>(6)
                        .unwrap_unchecked(),
                    row.try_get_by_index::<String>(7)
                        .unwrap_unchecked(),
                    added.format("%d.%m.%Y"),
                )
            }
        } else {
            // SAFETY: ban_reason = Some(...) guarantees that Some(...)
            unsafe {
                write!(
                    text,
                    "<br><br><b>❗️ Забанен на <tg-button type='url' style='danger' \
                     url='https://t.me/c/{0}/{sms_ids}'>{1}</tg-button> \
                     ({2})</b><blockquote expandable><b>Модератор: </b><a \
                     href='{3}'>{4}</a><br><b>Когда: </b>{5}",
                    chat_ids.some(),
                    TimeFormatted::<Utc>::new(removed)
                        .until_at(added.timestamp())
                        .case(Case::Vin),
                    row.try_get_by_index::<i16>(5)
                        .unwrap_unchecked(),
                    row.try_get_by_index::<String>(6)
                        .unwrap_unchecked(),
                    row.try_get_by_index::<String>(7)
                        .unwrap_unchecked(),
                    added.format("%d.%m.%Y"),
                )
            }
        };

        if !reason.is_empty() {
            let _ = write!(text, "<br><b>Причина: </b>{reason}</blockquote>");
        } else {
            text.push_str("</blockquote>");
        }
    }

    bot.send(
        JuzoAnswer::<SendRichMessage>::to(&message)
            .rich_message(InputRichMessage::new().html(text)),
    )
    .await?;

    Ok(())
}

pub async fn info_mute(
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
    let chat_ids = arch.chat_ids;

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
        .check::<43>(ModuleAccess::CustomM(&message, chat_ids.0))
        .await
    else {
        return Ok(());
    };

    let Ok(Some(_info)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            SELECT
                rank,
                added,
                removed,
                sms_ids,
                reason,
                moder_ids
            FROM c8
            WHERE
                (
                    c8.user_ids = {user.ids}
                    AND c8.chat_ids = {chat_ids}
                    AND c8.is_ban = false
                    AND (
                        c8.removed = 0
                        OR c8.removed > EXTRACT(EPOCH FROM NOW())::bigint
                    )
                )
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} У <a href='{1}'>{2}</a> не заглушён.",
            smail_pensil(true),
            user.link(),
            user.full_name()
        )))
        .await?;
        return Ok(());
    };

    Ok(())
}

pub async fn scam(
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

    if message
        .chat()
        .title()
        .is_some()
    {
        let true = module
            .check::<12>(ModuleAccess::M(&message))
            .await
        else {
            return Ok(());
        };
    }

    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            SELECT
                a3.reason,
                a3.added,
                COALESCE(u.full_name, ''),
                COALESCE(
                    'https://t.me/' || u.username,
                    'tg://openmessage/user_id=' || a3.agents_ids::text
                )
            FROM a3
            CROSS JOIN (
                SELECT EXISTS(
                    SELECT 1
                    FROM a
                    WHERE user_ids = {my_ids}
                        AND mask <> 0
                ) AS is_agent
            ) f
            LEFT JOIN u
                ON f.is_agent AND u.user_ids = a3.agents_ids
            WHERE a3.user_ids = {user.ids} AND a3.function = 0
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Пользователь не находится в базе скама.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    };

    let (reason, added, full_name) = unsafe {
        (
            row.try_get_by_index::<String>(0)
                .unwrap_unchecked(),
            Local
                .timestamp_opt(
                    row.try_get_by_index::<i64>(1)
                        .unwrap_unchecked(),
                    0,
                )
                .unwrap(),
            row.try_get_by_index::<String>(2)
                .unwrap_unchecked(),
        )
    };

    let mut text = if full_name.is_empty() {
        format!(
            "🗓 <a href='{0}'>{1}</a> находится в скам-базе.<blockquote expandable><b>Добавлен: \
             </b>{2}",
            user.link(),
            user.full_name(),
            added.format("%d.%m.%Y"),
        )
    } else {
        format!(
            "🗓 <a href='{0}'>{1}</a> находится в скам-базе.<blockquote expandable><b>Модератор: \
             </b><a href='{2}'>{full_name}</a> в {3}",
            user.link(),
            user.full_name(),
            unsafe {
                row.try_get_by_index::<String>(3)
                    .unwrap_unchecked()
            },
            added.format("%d.%m.%Y %H:%M"),
        )
    };

    if !reason.is_empty() {
        let _ = write!(text, "\n<b>Причина:</b> {reason}</blockquote>");
    } else {
        text.push_str("</blockquote>");
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    Ok(())
}

pub async fn _warn_list(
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
        .check::<17>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    let _chat_ids = message.chat().id();

    // let Ok(_info) = db.execute_raw(raw_sql!(
    //     Postgres,
    //     r#"

    //     "#
    // ))
    // .await
    // else {
    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
        "{0} ❕ <b>Предупреждения <a href='{1}'>{2}</a></b> пока отсутствуют",
        smail_pensil(true),
        user.link(),
        user.full_name()
    )))
    .await?;
    // };

    Ok(())
}
