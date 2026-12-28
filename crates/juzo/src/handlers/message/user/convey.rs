use core::fmt::Write;

use juzo_core::{
    application::{ParseTgLink, UserIndex, UserModel},
    common::{
        emojis::{smail_gold, smail_pensil, smail_score, smail_sweets, smail_warning},
        inflection::{plur_gold, plur_score, plur_sweets},
        tools::{parse::parse_amount, time::holiday_choice},
    },
    gender,
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::{methods::SendMessage, types::ReplyParameters};

use super::super::*;

pub async fn sweets(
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
    let args = result.args::<4>(text);
    let comment = &text[result.first_line];

    let (value, user): (u32, UserModel) = match args {
        ArgsResult::Some(args, len) => {
            let last = args[len - 1];

            if let Some(link) = ParseTgLink::new(&text[last]) {
                let Some(value) =
                    parse_amount(unsafe { text.get_unchecked(args[0].start..last.start) })
                else {
                    return Ok(());
                };
                let Ok(found_user) = user_ind
                    .fetch_user(link)
                    .await
                else {
                    return Ok(());
                };
                (value, found_user)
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
                let Some(value) =
                    parse_amount(unsafe { text.get_unchecked(args[0].start..last.end) })
                else {
                    return Ok(());
                };
                // SAFETY: TBA will never return None in message.from().
                (value, unsafe {
                    UserModel::new(
                        r.from()
                            .unwrap_unchecked(),
                    )
                    .db(&db)
                    .await
                })
            }
        }
        _ => return Ok(()),
    };

    if message
        .chat()
        .title()
        .is_some()
    {
        let true = module
            .check::<30>(ModuleAccess::M(&message))
            .await
        else {
            return Ok(());
        };
    }

    // SAFETY: TBA will never return None in message.from().
    let iam = unsafe {
        UserModel::new(
            message
                .from()
                .unwrap_unchecked(),
        )
        .db(&db)
        .await
    };

    if user.ids == iam.ids || value > 999_999_999 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <b>Перевод получился неудачным.</b> Не бойтесь, ваши {1} в безопасности =)",
            smail_warning(true),
            holiday_choice(&"леденцы", &"мандаринки", &"тыковки")
        )))
        .await?;
        return Ok(());
    }

    if !user.is_user {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} {1} передаются только избранным.",
            smail_pensil(true),
            holiday_choice(&"Леденцы", &"Мандаринки", &"Тыковки")
        )))
        .await?;
        return Ok(());
    } else if value == 0 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Даже ваш мешок знает, что ноль — это не перевод.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    } else if comment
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

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            WITH moved AS (
                UPDATE u2
                SET sweets = sweets - {value}
                WHERE user_ids = {iam.ids}
                    AND sweets >= {value}
                RETURNING sweets AS balance
            ),
            received AS (
                INSERT INTO u2 (user_ids, sweets)
                SELECT {user.ids}, {value}
                FROM moved
                ON CONFLICT (user_ids) DO UPDATE SET
                    sweets = u2.sweets + EXCLUDED.sweets
                RETURNING sweets AS balance
            ),
            logs AS (
                INSERT INTO u5 (
                    user_ids,
                    peer_ids,
                    balance,
                    amount,
                    log,
                    currency
                )
                SELECT
                    v.user_ids,
                    v.peer_ids,
                    v.balance,
                    v.amount,
                    v.log,
                    1
                FROM (
                    VALUES
                        ({iam.ids}, {user.ids}, (SELECT balance FROM moved), -{value}, 1),
                        ({user.ids}, {iam.ids}, (SELECT balance FROM received), {value}, 3)
                ) AS v (
                    user_ids,
                    peer_ids,
                    balance,
                    amount,
                    log
                )
                WHERE EXISTS (
                    SELECT 1
                    FROM moved
                )
            )
            SELECT EXISTS (
                SELECT 1
                FROM moved
            ) as affected;
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <b>Перевод получился неудачным.</b> Не бойтесь, ваши {1} в безопасности =)",
            smail_warning(true),
            holiday_choice(&"леденцы", &"мандаринки", &"тыковки")
        )))
        .await?;
        return Ok(());
    };

    let affected = row
        .try_get_by_index::<bool>(0)
        .unwrap_or(false);

    if !affected {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Ваш мешок не согласен с таким переводом.",
            smail_pensil(true),
        )))
        .await?;
        return Ok(());
    }

    let g1 = gender!(user.gender => ["a", ""]);
    let g2 = gender!(iam.gender => ["ница", ""]);

    let mut text = format!(
        "{0} <a href='{1}'>{2}</a> получил{g1} {3}",
        smail_sweets(true),
        user.link(),
        user.full_name(),
        plur_sweets(value).vin(),
    );

    let mut text_send = format!(
        "{0} Вам перевели {1}.<blockquote expandable><b>👤 Отправитель{g2}:</b> <a \
         href='{2}'>{3}</a>",
        smail_sweets(true),
        plur_sweets(value).vin(),
        iam.link(),
        iam.full_name(),
    );

    if !comment.is_empty() {
        let _ = write!(
            text,
            ".<blockquote expandable><b>💬 Подпись к переводу: </b>{comment}</blockquote>"
        );
        let _ = write!(
            text_send,
            "\n<b>💬 Подпись к переводу: </b>{comment}</blockquote>"
        );
    } else {
        text_send.push_str("</blockquote>");
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    let _ = bot
        .send(
            JuzoAnswer::<SendMessage>::to(&message)
                .text(text_send)
                .chat_id(user.ids.0)
                .business_connection_id_option::<&str>(None)
                .reply_parameters_option::<ReplyParameters>(None),
        )
        .await;

    Ok(())
}

pub async fn gold(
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
    let args = result.args::<4>(text);
    let comment = &text[result.first_line];

    let (value, user): (u32, UserModel) = match args {
        ArgsResult::Some(args, len) => {
            let last = args[len - 1];

            if let Some(link) = ParseTgLink::new(&text[last]) {
                let Some(value) =
                    parse_amount(unsafe { text.get_unchecked(args[0].start..last.start) })
                else {
                    return Ok(());
                };
                let Ok(found_user) = user_ind
                    .fetch_user(link)
                    .await
                else {
                    return Ok(());
                };
                (value, found_user)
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
                let Some(value) =
                    parse_amount(unsafe { text.get_unchecked(args[0].start..last.end) })
                else {
                    return Ok(());
                };
                // SAFETY: TBA will never return None in message.from().
                (value, unsafe {
                    UserModel::new(
                        r.from()
                            .unwrap_unchecked(),
                    )
                    .db(&db)
                    .await
                })
            }
        }
        _ => return Ok(()),
    };
    if message
        .chat()
        .title()
        .is_some()
    {
        let true = module
            .check::<40>(ModuleAccess::M(&message))
            .await
        else {
            return Ok(());
        };
    }

    // SAFETY: TBA will never return None in message.from().
    let iam = unsafe {
        UserModel::new(
            message
                .from()
                .unwrap_unchecked(),
        )
        .db(&db)
        .await
    };

    if user.ids == iam.ids {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <b>Перевод получился неудачным.</b> Не бойтесь, ваши золотые леденцы в \
             безопасности =)",
            smail_warning(true)
        )))
        .await?;
        return Ok(());
    }

    if !user.is_user {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Золотые леденцы передаются только избранным.",
            smail_pensil(true),
        )))
        .await?;
        return Ok(());
    } else if value == 0 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Даже ваш мешок знает, что ноль — это не перевод.",
            smail_pensil(true),
        )))
        .await?;
        return Ok(());
    } else if comment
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

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            WITH moved AS (
                UPDATE u2
                SET gold = gold::bigint - {value}
                WHERE user_ids = {iam.ids}
                    AND gold >= {value}
                RETURNING gold::bigint AS balance
            ),
            received AS (
                INSERT INTO u2 (user_ids, gold)
                SELECT {user.ids}, {value}
                FROM moved
                ON CONFLICT (user_ids) DO UPDATE SET
                    gold = u2.gold::bigint + EXCLUDED.gold::bigint
                RETURNING gold::bigint AS balance
            ),
            logs AS (
                INSERT INTO u5 (
                    user_ids,
                    peer_ids,
                    balance,
                    amount,
                    log,
                    currency
                )
                SELECT
                    v.user_ids,
                    v.peer_ids,
                    v.balance,
                    v.amount,
                    v.log,
                    3
                FROM (
                    VALUES
                        ({iam.ids}, {user.ids}, (SELECT balance FROM moved), -{value}, 2),
                        ({user.ids}, {iam.ids}, (SELECT balance FROM received), {value}, 4)
                ) AS v (
                    user_ids,
                    peer_ids,
                    balance,
                    amount,
                    log
                )
                WHERE EXISTS (
                    SELECT 1
                    FROM moved
                )
            )
            SELECT EXISTS (
                SELECT 1
                FROM moved
            ) AS affected;
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <b>Перевод получился неудачным.</b> Не бойтесь, ваши золотые леденцы в \
             безопасности =)",
            smail_warning(true)
        )))
        .await?;
        return Ok(());
    };

    let affected = row
        .try_get_by_index::<bool>(0)
        .unwrap_or(false);

    if !affected {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Ваш мешок не согласен с таким переводом.",
            smail_pensil(true),
        )))
        .await?;
        return Ok(());
    }

    let g1 = gender!(user.gender => ["a", ""]);
    let g2 = gender!(iam.gender => ["ница", ""]);

    let mut text = format!(
        "{0} <a href='{1}'>{2}</a> получил{g1} {3}",
        smail_gold(true),
        user.link(),
        user.full_name(),
        plur_gold(value).vin(),
    );

    let mut text_send = format!(
        "{0} Вам перевели {1}.<blockquote expandable><b>👤 Отправитель{g2}:</b> <a \
         href='{2}'>{3}</a>",
        smail_gold(true),
        plur_gold(value).vin(),
        iam.link(),
        iam.full_name(),
    );

    if !comment.is_empty() {
        let _ = write!(
            text,
            ".<blockquote expandable><b>💬 Подпись к переводу: </b>{comment}</blockquote>"
        );
        let _ = write!(
            text_send,
            "\n<b>💬 Подпись к переводу: </b>{comment}</blockquote>"
        );
    } else {
        text_send.push_str("</blockquote>");
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    let _ = bot
        .send(
            JuzoAnswer::<SendMessage>::to(&message)
                .text(text_send)
                .chat_id(user.ids.0)
                .business_connection_id_option::<&str>(None)
                .reply_parameters_option::<ReplyParameters>(None),
        )
        .await;

    Ok(())
}

pub async fn score(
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
    let args = result.args::<4>(text);
    let comment = &text[result.first_line];

    let (value, user): (u32, UserModel) = match args {
        ArgsResult::Some(args, len) => {
            let last = args[len - 1];

            if let Some(link) = ParseTgLink::new(&text[last]) {
                let Some(value) =
                    parse_amount(unsafe { text.get_unchecked(args[0].start..last.start) })
                else {
                    return Ok(());
                };
                let Ok(found_user) = user_ind
                    .fetch_user(link)
                    .await
                else {
                    return Ok(());
                };
                (value, found_user)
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
                let Some(value) =
                    parse_amount(unsafe { text.get_unchecked(args[0].start..last.end) })
                else {
                    return Ok(());
                };
                // SAFETY: TBA will never return None in message.from().
                (value, unsafe {
                    UserModel::new(
                        r.from()
                            .unwrap_unchecked(),
                    )
                    .db(&db)
                    .await
                })
            }
        }
        _ => return Ok(()),
    };

    if message
        .chat()
        .title()
        .is_some()
    {
        let true = module
            .check::<30>(ModuleAccess::M(&message))
            .await
        else {
            return Ok(());
        };
    }

    // SAFETY: TBA will never return None in message.from().
    let iam = unsafe {
        UserModel::new(
            message
                .from()
                .unwrap_unchecked(),
        )
        .db(&db)
        .await
    };

    if user.ids == iam.ids {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <b>Перевод получился неудачным.</b> Не бойтесь, ваши очки доната в безопасности \
             =)",
            smail_warning(true)
        )))
        .await?;
        return Ok(());
    }

    if !user.is_user {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Очки доната передаются только избранным.",
            smail_pensil(true),
        )))
        .await?;
        return Ok(());
    } else if value == 0 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Даже ваш мешок знает, что ноль — это не перевод.",
            smail_pensil(true),
        )))
        .await?;
        return Ok(());
    } else if comment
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

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            WITH moved AS (
                UPDATE u2
                SET score = score::bigint - {value}
                WHERE user_ids = {iam.ids}
                    AND score >= {value}
                RETURNING score::bigint AS balance
            ),
            received AS (
                INSERT INTO u2 (user_ids, score)
                SELECT {user.ids}, {value}
                FROM moved
                ON CONFLICT (user_ids) DO UPDATE SET
                    score = u2.score::bigint + EXCLUDED.score::bigint
                RETURNING score::bigint AS balance
            ),
            logs AS (
                INSERT INTO u5 (
                    user_ids,
                    peer_ids,
                    balance,
                    amount,
                    log,
                    currency
                )
                SELECT
                    v.user_ids,
                    v.peer_ids,
                    v.balance,
                    v.amount,
                    v.log,
                    2
                FROM (
                    VALUES
                        ({iam.ids}, {user.ids}, (SELECT balance FROM moved), -{value}, 1),
                        ({user.ids}, {iam.ids}, (SELECT balance FROM received), {value}, 2)
                ) AS v (
                    user_ids,
                    peer_ids,
                    balance,
                    amount,
                    log
                )
                WHERE EXISTS (
                    SELECT 1
                    FROM moved
                )
            )
            SELECT EXISTS (
                SELECT 1
                FROM moved
            ) AS affected;
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} <b>Перевод получился неудачным.</b> Не бойтесь, ваши очки доната в безопасности \
             =)",
            smail_warning(true)
        )))
        .await?;
        return Ok(());
    };

    let affected = row
        .try_get_by_index::<bool>(0)
        .unwrap_or(false);

    if !affected {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Ваш мешок не согласен с таким переводом.",
            smail_pensil(true),
        )))
        .await?;
        return Ok(());
    }

    let g1 = gender!(user.gender => ["a", ""]);
    let g2 = gender!(iam.gender => ["ница", ""]);

    let mut text = format!(
        "{0} <a href='{1}'>{2}</a> получил{g1} {3}",
        smail_score(true),
        user.link(),
        user.full_name(),
        plur_score(value).vin(),
    );

    let mut text_send = format!(
        "{0} Вам перевели {1}.<blockquote expandable><b>👤 Отправитель{g2}:</b> <a \
         href='{2}'>{3}</a>",
        smail_score(true),
        plur_score(value).vin(),
        iam.link(),
        iam.full_name(),
    );

    if !comment.is_empty() {
        let _ = write!(
            text,
            ".<blockquote expandable><b>💬 Подпись к переводу: </b>{comment}</blockquote>"
        );
        let _ = write!(
            text_send,
            "\n<b>💬 Подпись к переводу: </b>{comment}</blockquote>"
        );
    } else {
        text_send.push_str("</blockquote>");
    }

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    let _ = bot
        .send(
            JuzoAnswer::<SendMessage>::to(&message)
                .text(text_send)
                .chat_id(user.ids.0)
                .business_connection_id_option::<&str>(None)
                .reply_parameters_option::<ReplyParameters>(None),
        )
        .await;

    Ok(())
}
