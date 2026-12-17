use core::fmt::Write;

use juzo_core::{
    application::{JuzoAgent, UserIds, UserIndex, UserModel},
    common::emojis::{smail_pensil, smail_tick},
    db::bot::{managed, managed::ManagedInfo, prelude::ManagedBot},
    payloads::base::encode_token,
};
use sea_orm::{
    ColumnTrait, Condition, EntityTrait, FromQueryResult, QueryFilter, Set, raw_sql,
    sea_query::OnConflict,
};
use telers::{methods::SendMessage, utils::token::extract_bot_id};

use super::super::*;

pub async fn info(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    let Some(_) = JuzoAgent::and(&db)
        .user_ids(my_ids)
        .is_agent()
        .await
    else {
        return Ok(());
    };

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

    let Ok(Some(info)) = ManagedInfo::find_by_statement(raw_sql!(
        Postgres,
        r#"
        SELECT
            creator_ids,
            is_official,
            full_name,
            COALESCE(
                'https://t.me/' || username,
                'tg://openmessage/user_id=' || creator_ids::text
            ) AS link,
            COALESCE(mb.username, 'juzo_all') AS bot_username,
            mb.full_name AS bot_full_name
        FROM b
        JOIN u ON user_ids = creator_ids
        JOIN u AS mb ON mb.user_ids = managed_bot
        WHERE bot_ids = {user.ids}
        "#
    ))
    .one(&db)
    .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Данный бот не поддерживается Джузо.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    };

    let mut text = format!(
        "<tg-emoji emoji-id='5339267587337370029'>🤖</tg-emoji> <a href='{0}'>{1}</a> создан и \
         поддерживается <a href='https://t.me/{2}'>{3}</a>",
        user.link(),
        user.full_name(),
        info.bot_username,
        info.bot_full_name,
    );

    if !info.is_official {
        let _ = write!(
            text,
            ".\n&lt;/&gt; <b>Создатель:</b> <a href='{0}'>{1}</a> (<code>@{2}</code>)",
            info.link, info.full_name, info.creator_ids
        );
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    Ok(())
}

pub async fn set_official(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if result.args.is_empty() {
        return Ok(());
    }

    // SAFETY: TBA will never return None in message.from().
    let my_ids: UserIds = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id
    .into();

    if !my_ids.is_creator_bot() {
        return Ok(());
    }

    // SAFETY: The Command filter will not allow processing of a "None" value.
    let text = unsafe {
        message
            .text()
            .or_else(|| message.caption())
            .unwrap_unchecked()
    };
    let ArgsResult::Some([a1], ..) = result.args::<1>(text) else {
        return Ok(());
    };

    let token = &text[a1];
    let Some(bot_ids) = extract_bot_id(token) else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Токен не является валидным.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    };

    let secret_token = unsafe { encode_token(token.as_bytes()) };

    let model = managed::ActiveModel {
        bot_ids: Set(bot_ids.into()),
        creator_ids: Set(my_ids.into()),
        managed_bot: Set(392851555.into()),
        is_official: Set(true),
        token: Set(token.into()),
        secret_token: unsafe { Set(str::from_utf8_unchecked(&secret_token).into()) },
    };

    let _ = ManagedBot::insert(model)
        .on_conflict(
            OnConflict::column(managed::Column::BotIds)
                .update_columns([managed::Column::Token, managed::Column::SecretToken])
                .to_owned(),
        )
        .exec(&db)
        .await;

    // bot.send(
    //     SetWebhook::new("JUZO MEOW")
    //         .drop_pending_updates(true)
    //         .allowed_updates(ALLOWEDS_UPDATES)
    //         .secret_token(secret_token)
    // ).await?;

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
        "{0} Был создан санкционированный клон Джузо",
        smail_tick(true)
    )))
    .await?;

    Ok(())
}

pub async fn delete(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    // SAFETY: TBA will never return None in message.from().
    let my_ids: UserIds = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id
    .into();

    let Some(_) = JuzoAgent::and(&db)
        .user_ids(my_ids)
        .is_agent()
        .await
    else {
        return Ok(());
    };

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

    let delete_condition = Condition::all()
        .add_option((!my_ids.is_creator_bot()).then(|| managed::Column::IsOfficial.eq(false)));

    let res = ManagedBot::delete_by_id(user.ids)
        .filter(delete_condition)
        .exec(&db)
        .await;

    match res {
        Ok(r) if r.rows_affected > 0 => {
            bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                "{0} Клон <a href='{1}'>{2}</a> удалён",
                smail_tick(true),
                user.link(),
                user.full_name(),
            )))
            .await?;
        }
        _ => {
            bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                "{0} <a href='{1}'>{2}</a> является санкционированным клоном или вовсе не \
                 является клоном.",
                smail_pensil(true),
                user.link(),
                user.full_name(),
            )))
            .await?;
        }
    }

    Ok(())
}

/// добавить в бизнес мод и аргию команды тоже
pub async fn _changing_creator(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    let Some(_) = JuzoAgent::and(&db)
        .user_ids(my_ids)
        .is_agent()
        .await
    else {
        return Ok(());
    };

    let user_ind = UserIndex::new(&bot, &db);

    // SAFETY: The Command filter will not allow processing of a "None" value.
    let text = unsafe {
        message
            .text()
            .or_else(|| message.caption())
            .unwrap_unchecked()
    };
    let args = result.args::<2>(text);

    // тут два аргумента [a1: пользователь, a2: бот] или [a1: бот] и реплай бот

    let user: UserModel = match args {
        ArgsResult::Some([_, a2], 2) => {
            let Ok(found_user) = user_ind
                .search_user(&text[a2])
                .await
            else {
                return Ok(());
            };
            found_user
        }
        ArgsResult::Some([a1, ..], 1) => {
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
        _ => return Ok(()),
    };

    let res = ManagedBot::update(managed::ActiveModel {
        bot_ids: Set(123456789.into()),
        creator_ids: Set(user.ids),
        ..Default::default()
    })
    .exec(&db)
    .await;

    match res {
        Ok(_) => {
            bot.send(
                JuzoAnswer::<SendMessage>::to(&message)
                    .text(format!("{0} У {{}} сменился создатель", smail_tick(true))),
            )
            .await?;
        }
        _ => {
            bot.send(
                JuzoAnswer::<SendMessage>::to(&message)
                    .text(format!("{0} {{}} не является клоном.", smail_pensil(true))),
            )
            .await?;
        }
    }

    Ok(())
}
