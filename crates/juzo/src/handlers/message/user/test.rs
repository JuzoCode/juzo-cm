use core::fmt::Write;

use chrono::{Local, TimeZone};
use juzo_core::{
    common::{emojis::smail_pensil, inflection::plur_mark},
    domain::{ChatIds, UserModel},
    payloads::{
        base::PayloadType,
        callback::{Callback, CallbackKind},
    },
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::{
    methods::{SendMessage, SendRichMessage},
    types::{InlineKeyboardButton, InlineKeyboardMarkup, InputRichMessage, ReplyParameters},
};

use super::super::*;

pub async fn ping(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
        return Ok(());
    }

    if message
        .chat()
        .title()
        .is_some()
    {
        let module = ModuleChecker::new(&bot, &db);
        let true = module
            .check::<35>(ModuleAccess::M(&message))
            .await
        else {
            return Ok(());
        };
    }

    // SAFETY: TBA will never return None in message.from().
    let data = unsafe {
        Callback::new(CallbackKind::Ping).encode(
            message
                .from()
                .unwrap_unchecked()
                .id as u64,
        )
    };

    bot.send(
        JuzoAnswer::<SendMessage>::to(&message)
            .text("ПОНГ")
            .reply_markup(InlineKeyboardMarkup::new([[InlineKeyboardButton::new(
                "Мяу",
            )
            .callback_data(data)
            .style("primary")]])),
    )
    .await?;

    Ok(())
}

#[cfg(debug_assertions)]
pub async fn _juzo_say(
    bot: Bot,
    message: Message,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
        return Ok(());
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(""))
        .await?;

    Ok(())
}

pub async fn my_spam(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
        return Ok(());
    }

    // SAFETY: TBA will never return None in message.from().
    let iam: UserModel = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .into();

    let antispam = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            SELECT
                a3.reason AS spam_reason,
                a2.reason AS take_reason,
                u.full_name,
                COALESCE(
                    'https://t.me/' || u.username,
                    'tg://openmessage/user_id=' || a2.agents_ids::text
                    ) AS link,
                a2.count,
                a2.removed
            FROM (SELECT {iam.ids} AS user_ids) AS base
            LEFT JOIN (
                SELECT
                    removed,
                    reason,
                    agents_ids,
                    COUNT(*) OVER () AS count
                FROM a2
                WHERE user_ids = {iam.ids}
                ORDER BY removed DESC
                LIMIT 1
            ) AS a2
                ON true
            LEFT JOIN a3
                ON a3.user_ids = base.user_ids
                AND a3.function = 2
            LEFT JOIN u
                ON u.user_ids = a2.agents_ids
            "#
        ))
        .await
        .ok()
        .flatten();

    let spam_reason = antispam
        .as_ref()
        .and_then(|row| {
            row.try_get_by_index::<String>(0)
                .ok()
        });

    let take_reason = antispam
        .as_ref()
        .and_then(|row| {
            row.try_get_by_index::<String>(1)
                .ok()
        });

    let mut text = format!(
        "<b>Баны <a href='{0}'>{1}</a>.</b>\n",
        iam.link(),
        iam.full_name()
    );
    let mut meow = "\n🗓 Вы абсолютно чисты и <b>не имеете выносов</b> в базе «Джузо-антиспам»";

    if let Some(reason) = spam_reason {
        text.push_str("* В базе <b>«Джузо-антиспам»</b>");
        meow = "\n🗓 Вы <b>не имеете выносов</b> в базе «Джузо-антиспам»";

        if !reason.is_empty() {
            let _ = write!(
                text,
                ".<blockquote expandable><b>Причина: </b>{reason}</blockquote>\n"
            );
        } else {
            text.push_str("\n");
        }
    }

    if let Some(reason) = take_reason {
        // SAFETY: take_reason = Some(...) guarantees that antispam = Some(...)
        let row = unsafe { antispam.unwrap_unchecked() };

        let (full_name, link, count, removed) = unsafe {
            (
                row.try_get_by_index::<String>(2)
                    .unwrap_unchecked(),
                row.try_get_by_index::<String>(3)
                    .unwrap_unchecked(),
                row.try_get_by_index::<i64>(4)
                    .unwrap_unchecked(),
                Local
                    .timestamp_opt(
                        row.try_get_by_index::<i64>(5)
                            .unwrap_unchecked(),
                        0,
                    )
                    .unwrap(),
            )
        };

        let _ = write!(
            text,
            "\n🗓 Последний вынос из базы <b>«Джузо-антиспам»</b>\n* В сумме <b>{0}",
            plur_mark(count as u64)
        );

        if !reason.is_empty() {
            let _ = write!(
                text,
                ".</b>\n<blockquote expandable><b>Причина: </b>{reason}\n<b>Модератор: </b><a \
                 href='{link}'>{full_name}</a> в {0}</blockquote>",
                removed.format("%d.%m.%Y %H:%M")
            );
        } else {
            let _ = write!(
                text,
                ".</b>\n<blockquote expandable><b>Модератор: </b><a href='{link}'>{full_name}</a> \
                 {0}</blockquote>",
                removed.format("%d.%m.%Y %H:%M")
            );
        }
    } else {
        text.push_str(meow)
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    Ok(())
}

pub async fn time_sms(
    bot: Bot,
    message: Message,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    // SAFETY: The Command filter will not allow processing of a "None" value.
    let text = unsafe {
        message
            .text()
            .or_else(|| message.caption())
            .unwrap_unchecked()
    };
    let args = result.args::<1>(text);

    let (label, value, reply_to): (&str, i64, Option<&Message>) = match args {
        ArgsResult::Some([a1], ..) => {
            let Ok(value) = text[a1].parse() else {
                return Ok(());
            };
            ("Входное UNIX-время", value, message.reply_to_message())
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
                bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                    "{0} Для показа времени, ответьте на любое сообщение.",
                    smail_pensil(true)
                )))
                .await?;
                return Ok(());
            };

            let (label, value) = r
                .forward_origin()
                .map_or(
                    ("Время отправления сообщения", r.date()),
                    |f| {
                        (
                            "Исходное время отправления пересланного сообщения",
                            f.date(),
                        )
                    },
                );

            (label, value, Some(r))
        }
        ArgsResult::Unk => return Ok(()),
    };

    if value <= 0 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Время должно начинаться после нуля.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    }

    let mut answer = JuzoAnswer::<SendMessage>::to(&message).text(format!(
        "<tg-emoji emoji-id='5255971360965930740'>🕓</tg-emoji> {label}: <tg-time unix='{value}' \
         format='T'>juzo</tg-time>"
    ));

    if let Some(r) = reply_to {
        answer = answer.reply_parameters(ReplyParameters::new().message_id(r.message_id()));
    }

    bot.send(answer).await?;

    Ok(())
}

pub async fn sms_ids(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
        return Ok(());
    }

    let module = ModuleChecker::new(&bot, &db);
    let true = module
        .check::<36>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    let id = message
        .reply_to_message()
        .map_or(message.message_id(), |r| r.message_id());

    bot.send(
        JuzoAnswer::<SendMessage>::to(&message)
            .text(format!("🗓 ID данного сообщения: <code>{id}</code>")),
    )
    .await?;

    Ok(())
}

pub async fn show_thread_link(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
        return Ok(());
    }

    let module = ModuleChecker::new(&bot, &db);
    let true = module
        .check::<44>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    if let Some(true) = message.chat().is_forum() {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Ветка не сработает с включёнными темами.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    };

    let Some(r) = message.reply_to_message() else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Вы не сделали ответ ни на какое сообщение.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    };

    let thread_ids = r
        .message_thread_id()
        .unwrap_or(r.message_id());
    let reply_ids = r.message_id();

    let chat_ids = ChatIds(message.chat().id()).some();

    let url = format!("https://t.me/c/{chat_ids}/{reply_ids}?thread={thread_ids}");

    bot.send(
        JuzoAnswer::<SendRichMessage>::to(&message)
            .rich_message(InputRichMessage::new().html(format!(
                "<tg-emoji emoji-id='5388573867730052797'>🧵</tg-emoji> Отдельная ветка \
                 <tg-button type='url' url='{url}'>этого</tg-button> \
                 сообщения.<tg-button-row><tg-button type='url' \
                 url='{url}'>Перейти</tg-button></tg-button-row>",
            )))
            .reply_parameters(ReplyParameters::new().message_id(reply_ids)),
    )
    .await?;

    Ok(())
}
