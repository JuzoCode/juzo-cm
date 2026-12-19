use core::{fmt::Write, intrinsics::unreachable};

use jiff::{Timestamp, tz::TimeZone};
use juzo_core::{
    application::{JuzoAgent, UserIndex, UserModel},
    common::inflection::plur_mark,
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::methods::SendMessage;

use super::super::*;

async fn show_core(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
    full: bool,
) -> HandlerResult<()> {
    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    let Some(mask) = JuzoAgent::or(&db)
        .user_ids(my_ids)
        .is_agent()
        .is_spam()
        .await
    else {
        return Ok(());
    };

    if mask & 1 == 0 && full {
        return Ok(());
    }

    let user_ind = UserIndex::new(&bot, &db);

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
            } else if message
                .business_connection_id()
                .is_some()
            {
                message.chat().into()
            } else {
                return Ok(());
            }
        },
        ArgsResult::Unk => return Ok(()),
    };

    let (blocks, rows) = tokio::join!(
        db.query_all_raw(raw_sql!(
            Postgres,
            r#"
            SELECT
                u.full_name,
                COALESCE(
                    'https://t.me/' || u.username,
                    'tg://openmessage/user_id=' || a3.agents_ids::text
                ) AS link,
                a3.added,
                a3.reason,
                a3.function
            FROM a3
            LEFT JOIN u
                ON u.user_ids = a3.agents_ids
            WHERE
                a3.user_ids = {user.ids}
            "#
        )),
        db.query_all_raw(raw_sql!(
            Postgres,
            r#"
            SELECT
                u.full_name,
                COALESCE(
                    'https://t.me/' || u.username,
                    'tg://openmessage/user_id=' || a.agents_ids::text
                ) AS link,
                a.removed,
                a.count,
                a.reason,
                a.function
            FROM (
                SELECT DISTINCT ON (function)
                    agents_ids,
                    removed,
                    reason,
                    function,
                    COUNT(*) OVER (PARTITION BY function) AS count
                FROM a2
                WHERE
                    user_ids = {user.ids}
                    AND function IN (1, 2)
                ORDER BY
                    function,
                    removed DESC,
                    ids DESC
            ) a
            LEFT JOIN u
                ON u.user_ids = a.agents_ids
            "#
        )),
    );

    let blocks = blocks.unwrap_or_default();
    let rows = rows.unwrap_or_default();

    if blocks.is_empty() && rows.is_empty() {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "<b>Баны <a href='{0}'>{1}</a>.</b>\n\n🗓 Абсолютно чист и <b>не имеет выносов</b> в \
             базах Джузо",
            user.link(),
            user.full_name()
        )))
        .await?;
        return Ok(());
    }

    let mut text = format!(
        "<b>Баны <a href='{0}'>{1}</a>.</b>\n",
        user.link(),
        user.full_name()
    );

    for row in &rows {
        let (full_name, link, removed, count, reason, function) = unsafe {
            (
                row.try_get_by_index::<String>(0)
                    .unwrap_unchecked(),
                row.try_get_by_index::<String>(1)
                    .unwrap_unchecked(),
                Timestamp::from_second(
                    row.try_get_by_index::<i64>(2)
                        .unwrap_unchecked(),
                )
                .unwrap_unchecked()
                .to_zoned_datetime(TimeZone::system()),
                row.try_get_by_index::<i64>(3)
                    .unwrap_unchecked(),
                row.try_get_by_index::<String>(4)
                    .unwrap_unchecked(),
                row.try_get_by_index::<i16>(5)
                    .unwrap_unchecked(),
            )
        };

        let f = match function {
            1 => "Juzo | Ignore System",
            2 => "Джузо-антиспам",
            _ => unsafe { unreachable() },
        };

        let _ = write!(
            text,
            "\n🗓 Последний вынос из базы <b>«{f}»</b>\n* В сумме <b>{0}</b>.",
            plur_mark(count as u64)
        );

        if !reason.is_empty() {
            let _ = writeln!(
                text,
                "\n<blockquote expandable><b>Причина: </b>{reason}\n<b>Модератор: </b><a \
                 href='{link}'>{full_name}</a> в {0}</blockquote>",
                removed.strftime("%d.%m.%Y %H:%M")
            );
        } else {
            let _ = writeln!(
                text,
                "\n<blockquote expandable><b>Модератор: </b><a href='{link}'>{full_name}</a> в \
                 {0}</blockquote>",
                removed.strftime("%d.%m.%Y %H:%M")
            );
        }
    }

    for block in &blocks {
        let (full_name, link, added, reason, function) = unsafe {
            (
                block
                    .try_get_by_index::<String>(0)
                    .unwrap_unchecked(),
                block
                    .try_get_by_index::<String>(1)
                    .unwrap_unchecked(),
                Timestamp::from_second(
                    block
                        .try_get_by_index::<i64>(2)
                        .unwrap_unchecked(),
                )
                .unwrap_unchecked()
                .to_zoned_datetime(TimeZone::system()),
                block
                    .try_get_by_index::<String>(3)
                    .unwrap_unchecked(),
                block
                    .try_get_by_index::<i16>(4)
                    .unwrap_unchecked(),
            )
        };

        let (smail, f) = match function {
            0 => ("🗓", "Находится в скам-базе."),
            1 => ("🤐", "В режиме игнора команд."),
            2 => ("📛", "Находится в базе «Джузо-антиспам»"),
            _ => unsafe { unreachable() },
        };

        let _ = write!(
            text,
            "\n{smail} <b>{f}</b>\n<blockquote expandable><b>Модератор: </b><a \
             href='{link}'>{full_name}</a> в {0}",
            added.strftime("%d.%m.%Y %H:%M")
        );

        if !reason.is_empty() {
            let _ = writeln!(text, "\n<b>Причина: </b>{reason}</blockquote>");
        } else {
            text.push_str("</blockquote>\n");
        }
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    Ok(())
}

pub async fn show(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
    show_core(bot, message, db, result, false).await
}

pub async fn show_full(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
    show_core(bot, message, db, result, true).await
}
