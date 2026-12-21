use core::fmt::Write;

use juzo_core::{application::FullName, common::validation::is_premium_id};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::{
    methods::{GetMe, SendMessage},
    types::{BotFullInfo, Chat, InlineKeyboardButton, InlineKeyboardMarkup},
};

use super::super::*;

pub async fn yes(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
        return Ok(());
    }

    let Ok(rows) = db
        .query_all_raw(raw_sql!(
            Postgres,
            r#"
            SELECT
                u.full_name,
                'https://t.me/' || u.username AS link
            FROM a
            INNER JOIN u
                ON u.user_ids = a.user_ids
               AND u.username IS NOT NULL
            WHERE a.show AND a.mask <> 0;
            "#
        ))
        .await
    else {
        return Ok(());
    };

    let gme = bot
        .send(GetMe::new())
        .await
        .unwrap_or(
            BotFullInfo::new(
                7904911220i64,
                // По TBA параметр is_bot всегда равен true...
                // Ну вот, врут, тут равен false
                false,
                "Juzo | Чат-менеджер",
                false,
                false,
                false,
                false,
                false,
                false,
                false,
                false,
                false,
                false,
                false,
                false,
            )
            .username("juzo_cm_bot"),
        );

    let full_name = FullName::new(&gme.first_name, None);
    let smail = if is_premium_id(gme.id) {
        "<tg-emoji emoji-id='5275990830597847927'>👩‍💻</tg-emoji>"
    } else {
        "<tg-emoji emoji-id='5278660019628322818'>👨‍💻</tg-emoji>"
    };

    let mut first = true;
    // SAFETY: bots always have a username
    let username = unsafe {
        gme.username
            .unwrap_unchecked()
    };

    let mut text = format!(
        "{smail} <b><a href='https://t.me/{username}'>{0}</a> приветствует вас!</b>\n \
         * <code>мой спам</code> — проверить, есть ли вы в базе «Джузо-антиспам».\n \
         <tg-emoji emoji-id='5235608693382359376'>📖</tg-emoji> \
         <a href='https://teletype.media/@juzo_cm/EULA'>Пользовательское соглашение</a>",
        full_name.as_str()
    );

    for row in rows {
        let (Ok(full_name), Ok(link)) = (
            row.try_get_by_index::<String>(0),
            row.try_get_by_index::<String>(1),
        ) else {
            continue;
        };

        if first {
            text.push_str("\n\n👨‍💻 <b>Агенты поддержки</b>, которые могут ответить на ваши вопросы");
            first = false;
        }

        let _ = write!(text, "\n<a href='{link}'>{full_name}</a>");
    }

    text.push_str(
        "\n\n\
         <tg-emoji emoji-id='5431736674147114227'>🗂</tg-emoji> Список всех команд \
         <a href='https://teletype.in/@juzo_cm/commands'>с их описанием</a>.\n\
         <tg-emoji emoji-id='5233655234881960585'>👥</tg-emoji> Официальный \
         <a href='https://juzo_cm_chat.t.me'>чат поддержки бота</a>.\n\
         <tg-emoji emoji-id='5233686845841256733'>📢</tg-emoji> <a href='https://juzo_cm.t.me'>Канал</a> \
         с важными новостями.\n\
         <tg-emoji emoji-id='5233471539130705049'>📚</tg-emoji> <a href='https://juzosup.t.me'>Канал</a> \
         с полезными статьями.",
    );

    bot.send(
        JuzoAnswer::<SendMessage>::to(&message)
            .text(text)
            .reply_markup(InlineKeyboardMarkup::new([[InlineKeyboardButton::new(
                "Добавить меня в чат",
            )
            .url(format!(
                "https://t.me/{username}?startgroup=juzo&admin=change_info+restrict_members+delete_messages+pin_messages+invite_users"
            ))]])),
    )
    .await?;

    Ok(())
}

pub async fn help(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
        return Ok(());
    }

    if let Chat::Private(_) = message.chat() {
        return yes(bot, message, Extension(db), Extension(result)).await;
    }

    let module = ModuleChecker::new(&bot, &db);
    let true = module
        .check::<35>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    let Ok(rows) = db
        .query_all_raw(raw_sql!(
            Postgres,
            r#"
            SELECT
                u.full_name,
                'https://t.me/' || u.username AS link
            FROM a
            INNER JOIN u
                ON u.user_ids = a.user_ids
               AND u.username IS NOT NULL
            WHERE a.show AND a.mask <> 0;
            "#
        ))
        .await
    else {
        return Ok(());
    };

    let mut first = true;
    let mut text = String::from("<tg-emoji emoji-id='5471999544415783597'>📖</tg-emoji> Помощь по боту<b> <a href='https://juzo_cm_bot.t.me'>Juzo | Чат-менеджер</a></b>");

    for row in rows {
        let (Ok(full_name), Ok(link)) = (
            row.try_get_by_index::<String>(0),
            row.try_get_by_index::<String>(1),
        ) else {
            continue;
        };

        if first {
            text.push_str("\n\n<b>Агенты поддержки:</b> (им можно задать вопросы)");
            first = false;
        }

        let _ = write!(text, "\n<a href='{link}'>{full_name}</a>");
    }

    text.push_str(
        "\n\n\
         <tg-emoji emoji-id='5431736674147114227'>🗂</tg-emoji> Список всех команд \
         <a href='https://teletype.in/@juzo_cm/commands'>с их описанием</a>.\n\
         <tg-emoji emoji-id='5233655234881960585'>👥</tg-emoji> Официальный \
         <a href='https://juzo_cm_chat.t.me'>чат поддержки бота</a>.\n\
         <tg-emoji emoji-id='5233686845841256733'>📢</tg-emoji> <a href='https://juzo_cm.t.me'>Канал</a> \
         с важными новостями.\n\
         <tg-emoji emoji-id='5233471539130705049'>📚</tg-emoji> <a href='https://juzosup.t.me'>Канал</a> \
         с полезными статьями.",
    );

    let keyboard = InlineKeyboardMarkup::new([
        [
            InlineKeyboardButton::new("🗂 Команды").url("https://teletype.in/@juzo_cm/commands"),
            InlineKeyboardButton::new("👥 Чат поддержки").url("https://juzo_cm_chat.t.me"),
        ],
        [
            InlineKeyboardButton::new("📚 Полезные статьи").url("https://juzosup.t.me"),
            InlineKeyboardButton::new("📢 Канал бота").url("https://juzo_cm.t.me"),
        ],
    ]);

    bot.send(
        JuzoAnswer::<SendMessage>::to(&message)
            .text(text)
            .reply_markup(keyboard),
    )
    .await?;

    Ok(())
}
