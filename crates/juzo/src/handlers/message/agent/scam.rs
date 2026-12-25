use juzo_core::{
    application::{JuzoAgent, UserIds, UserIndex, UserModel},
    common::emojis::{smail_pensil, smail_tick, smail_warning},
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::{methods::SendMessage, types::ReplyParameters};

use super::super::*;

pub async fn add(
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
        .is_spam()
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
    let comment = &text[result.first_line];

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
                    !matches!(r, Message::ForumTopicCreated(_))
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

    let Ok(_) = db
        .execute_raw(raw_sql!(
            Postgres,
            r#"
            INSERT INTO a3 (
                user_ids,
                function,
                agents_ids,
                reason
            )
            SELECT
                {user.ids},
                0,
                {my_ids},
                {comment}
            ON CONFLICT (user_ids, function) DO UPDATE SET
                reason = EXCLUDED.reason,
                agents_ids = EXCLUDED.agents_ids,
                added = EXTRACT(EPOCH FROM NOW())
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <a href='{1}'>{2}</a> не был занесён в базу скама.",
            smail_warning(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    };

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
        "{0} <a href='{1}'>{2}</a> занесён в «Juzo | Scam System»",
        smail_tick(true),
        user.link(),
        user.full_name(),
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
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    let Some(_) = JuzoAgent::and(&db)
        .user_ids(my_ids)
        .is_agent()
        .is_spam()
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
                    !matches!(r, Message::ForumTopicCreated(_))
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

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            DELETE FROM a3
            WHERE user_ids = {user.ids}
                AND function = 0
            RETURNING 1
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <a href='{1}'>{2}</a> не был вынесен из базы скама.",
            smail_warning(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    };

    // SAFETY: EXISTS always returns a non-NULL bool, so try_get cannot fail
    let deleted = unsafe {
        row.try_get_by_index::<bool>(0)
            .unwrap_unchecked()
    };

    if !deleted {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <a href='{1}'>{2}</a> не находится в базе скама.",
            smail_pensil(true),
            user.link(),
            user.full_name(),
        )))
        .await?;
        return Ok(());
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
        "{0} <a href='{1}'>{2}</a> вынесен из «Juzo | Scam System»",
        smail_tick(true),
        user.link(),
        user.full_name(),
    )))
    .await?;

    let _ = bot
            .send(
                JuzoAnswer::<SendMessage>::to(&message)
                    .text(
                        "🗓 Вас вынесли из «Juzo | Scam System».\n<b>Впредь больше не нарушайте</b>, \
                         лучше почитайте моё <a href='https://teletype.in/@juzo_cm/EULA'>пользовательское \
                         соглашение</a> =)",
                    )
                    .chat_id(user.ids.0)
                    .business_connection_id_option::<&str>(None)
                    .reply_parameters_option::<ReplyParameters>(None),
            ).await;

    Ok(())
}
