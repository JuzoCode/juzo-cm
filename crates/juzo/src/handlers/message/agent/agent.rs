use juzo_core::{
    application::{UserIds, UserIndex, UserModel},
    common::emojis::{smail_pensil, smail_tick, smail_warning},
    db::agent::{agent, prelude::Agent},
    domain::UserModelExt,
    gender,
};
use sea_orm::{ConnectionTrait, EntityTrait, QuerySelect, Set, raw_sql, sea_query::OnConflict};
use telers::{methods::SendMessage, types::ReplyParameters};

use super::super::*;

async fn add_core(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
    mask: i16,
    title: &str,
) -> HandlerResult<()> {
    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    let Ok(Some(true)) = Agent::find_by_id(my_ids)
        .select_only()
        .column(agent::Column::AddAgent)
        .into_tuple::<bool>()
        .one(&db)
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
        ArgsResult::Some([a1], _) => {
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
            if let Some(r) = message.reply_to_message() {
                UserModel::new(
                    &db,
                    r.from()
                        .unwrap_unchecked(),
                )
                .await
            } else if message
                .business_connection_id()
                .is_some()
            {
                UserModel::new(&db, message.chat()).await
            } else {
                return Ok(());
            }
        },
        ArgsResult::Unk => return Ok(()),
    };

    let Ok(raw) = db
        .execute_raw(raw_sql!(
            Postgres,
            r#"
            INSERT INTO a (user_ids, mask)
            VALUES ({user.ids}, {mask})
            ON CONFLICT (user_ids) DO UPDATE SET
                mask = a.mask | EXCLUDED.mask
            WHERE a.mask | EXCLUDED.mask <> a.mask
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Не получилось назначить <a href='{1}'>{2}</a>.",
            smail_warning(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    };

    if raw.rows_affected() == 0 {
        let g1 = gender!(user.gender => ["ей", "ему"]);

        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Я думаю, а думать я не умею. Но даже я понял, что {g1} это не пригодится.",
            smail_pensil(true),
        )))
        .await?;
    } else {
        let (g1, g2, g3) = gender!(user.gender => [("ка", "а", "кой"), ("", "", "ом")]);

        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Агент{g1}{title} <a href='{1}'>{2}</a> назначен{g2}",
            smail_tick(true),
            user.link(),
            user.full_name(),
        )))
        .await?;

        let _ = bot
            .send(
                JuzoAnswer::<SendMessage>::to(&message)
                    .text(format!(
                        "👨‍💻 Вы были назначены агент{g3}{title} поддержки «Juzo | Чат-Менеджер»"
                    ))
                    .chat_id(user.ids.0)
                    .business_connection_id_option::<&str>(None)
                    .reply_parameters_option::<ReplyParameters>(None),
            )
            .await;
    }

    Ok(())
}

pub async fn add(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
    add_core(bot, message, db, result, 1, "").await
}

pub async fn add_spam(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
    add_core(bot, message, db, result, 2, " антиспама").await
}

pub async fn add_main(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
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

    add_core(bot, message, db, result, 4, " для назначения").await
}

async fn delete_core(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
    mask: i16,
    title: &str,
) -> HandlerResult<()> {
    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    let Ok(Some(true)) = Agent::find_by_id(my_ids)
        .select_only()
        .column(agent::Column::AddAgent)
        .into_tuple::<bool>()
        .one(&db)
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
        ArgsResult::Some([a1], _) => {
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
            if let Some(r) = message.reply_to_message() {
                UserModel::new(
                    &db,
                    r.from()
                        .unwrap_unchecked(),
                )
                .await
            } else if message
                .business_connection_id()
                .is_some()
            {
                UserModel::new(&db, message.chat()).await
            } else {
                return Ok(());
            }
        },
        ArgsResult::Unk => return Ok(()),
    };

    let Ok(raw) = db
        .execute_raw(raw_sql!(
            Postgres,
            r#"
            UPDATE a
            SET mask = mask & ~{mask}
            WHERE user_ids = {user.ids}
                AND (mask & ~{mask}) <> mask
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Не получилось разжаловать <a href='{1}'>{2}</a>.",
            smail_warning(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    };

    if raw.rows_affected() == 0 {
        let g1 = gender!(user.gender => ["ей", "ему"]);

        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Я думаю, а думать я не умею. Но даже я понял, что {g1} это не пригодится.",
            smail_pensil(true),
        )))
        .await?;
    } else {
        let (g1, g2) = gender!(user.gender => [("ка", "а"), ("", "")]);

        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Агент{g1}{title} <a href='{1}'>{2}</a> разжалован{g2}",
            smail_tick(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
    }

    Ok(())
}

pub async fn delete(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
    add_core(bot, message, db, result, 1, "").await
}

pub async fn delete_spam(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
    add_core(bot, message, db, result, 2, " антиспама").await
}

pub async fn delete_main(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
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

    add_core(bot, message, db, result, 4, " для назначения").await
}

async fn edit_show_core(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
    show: bool,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
        return Ok(());
    }

    let iam: UserModel = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .into();

    let Ok(Some((is_agent, is_spam))) = Agent::find_by_id(iam.ids)
        .select_only()
        .columns([agent::Column::Agent, agent::Column::Spam])
        .into_tuple::<(bool, bool)>()
        .one(&db)
        .await
    else {
        return Ok(());
    };

    if !is_agent && !is_spam {
        return Ok(());
    }

    let model = agent::ActiveModel {
        user_ids: Set(iam.ids),
        show: Set(show),
        ..Default::default()
    };

    let _ = Agent::insert(model)
        .on_conflict(
            OnConflict::column(agent::Column::UserIds)
                .update_column(agent::Column::Show)
                .to_owned(),
        )
        .exec(&db)
        .await;

    if show {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <a href='{1}'>Вы</a> включили свою видимость",
            smail_tick(true),
            iam.link()
        )))
        .await?;
    } else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <a href='{1}'>Вы</a> выключили свою видимость",
            smail_tick(true),
            iam.link()
        )))
        .await?;
    }

    Ok(())
}

pub async fn edit_show_true(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
    edit_show_core(bot, message, db, result, true).await
}

pub async fn edit_show_false(
    bot: Bot,
    message: Message,
    db: Extension<DbConn>,
    result: Extension<CommandResult>,
) -> HandlerResult<()> {
    edit_show_core(bot, message, db, result, false).await
}
