use core::{cmp::Reverse, fmt::Write};

use juzo_core::{
    application::{JuzoAgent, ParseTgLink, UserIndex, UserModel},
    common::{
        emojis::{
            smail_asterisks, smail_gold, smail_pensil, smail_score, smail_sweets, smail_tick,
            smail_warning,
        },
        inflection::{plur_asterisks, plur_gold, plur_score, plur_sweets},
    },
    gender,
};
use sea_orm::{
    ConnectionTrait, raw_sql, sea_query::value::prelude::rust_decimal::prelude::ToPrimitive,
    sqlx::types::Decimal,
};
use telers::methods::SendMessage;

use super::super::*;

pub async fn yes(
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
    let args = result.args::<6>(text);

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
                let found_user = if let Some(r) = message
                    .reply_to_message()
                    .filter(|r| {
                        !matches!(r, Message::ForumTopicCreated(_))
                            && !r
                                .is_automatic_forward()
                                .unwrap_or(false)
                    }) {
                    // SAFETY: TBA will never return None in message.from().
                    unsafe {
                        UserModel::new(
                            r.from()
                                .unwrap_unchecked(),
                        )
                        .db(&db)
                        .await
                    }
                } else if message
                    .business_connection_id()
                    .is_some()
                {
                    UserModel::new(message.chat())
                        .db(&db)
                        .await
                } else {
                    return Ok(());
                };
                unsafe { (text.get_unchecked(args[0].start..last.end), found_user) }
            }
        }
        _ => return Ok(()),
    };

    let bytes = system.as_bytes();

    let mut functions: i16 = 0;
    let mut start = 0;

    for i in 0..=bytes.len() {
        if i != bytes.len() && bytes[i] != b' ' && bytes[i] != b',' {
            continue;
        }

        if start != i {
            match &bytes[start..i] {
                CANDY => functions |= 1,
                SS | STARS => functions |= 2,
                COINS => return Ok(()),
                // COINS => functions |= 4,
                GOLD => functions |= 8,
                SCORE => functions |= 16,
                BAG => functions |= 32,
                _ => return Ok(()),
            }

            if functions > 32 {
                return Ok(());
            }
        }

        if i == bytes.len() || functions == 31 {
            break;
        }

        start = i + 1;
    }

    let functions = functions | (functions >> 5) * 31;

    let row = match db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            WITH zeroing AS (
                UPDATE u2 SET
                    sweets = CASE WHEN ({functions} & 1) != 0 THEN 0 ELSE sweets END,
                    asterisks = CASE WHEN ({functions} & 2) != 0 THEN 0::oid ELSE asterisks END,
                    coins = CASE WHEN ({functions} & 4) != 0 THEN 0::oid ELSE coins END,
                    gold = CASE WHEN ({functions} & 8) != 0 THEN 0::oid ELSE gold END,
                    score = CASE WHEN ({functions} & 16) != 0 THEN 0::oid ELSE score END
                WHERE user_ids = {user.ids}
                    AND (
                        (({functions} & 1) != 0 AND sweets > 0)
                        OR (({functions} & 2) != 0 AND asterisks > 0::oid)
                        OR (({functions} & 4) != 0 AND coins > 0::oid)
                        OR (({functions} & 8) != 0 AND gold > 0::oid)
                        OR (({functions} & 16) != 0 AND score > 0::oid)
                    )
                RETURNING old.sweets, old.asterisks, old.coins, old.gold, old.score
            ),
            logging AS (
                INSERT INTO u5 (
                    user_ids,
                    peer_ids,
                    balance,
                    amount,
                    log,
                    currency
                )
                SELECT {user.ids}, {my_ids}, 0, -v.balance, v.log, v.currency
                FROM zeroing
                CROSS JOIN LATERAL (
                    VALUES
                        (1, 4, 1, zeroing.sweets),
                        (3, 5, 8, zeroing.gold::bigint),
                        (2, 3, 16, zeroing.score::bigint)
                ) AS v (currency, log, bit, balance)
                WHERE ({functions} & v.bit) != 0 AND v.balance > 0
            )
            SELECT
                trunc(zeroing.sweets),
                zeroing.asterisks,
                zeroing.gold,
                zeroing.score
            FROM zeroing
            "#
        ))
        .await
    {
        Ok(Some(row)) => row,
        Ok(None) => {
            let g1 = gender!(user.gender => ["ей", "ему"]);

            bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                "{0} У <a href='{1}'>{2}</a> не осталось ничего, кроме пыли да мрака, хоть бы \
                 {g1} это оставили.",
                smail_pensil(true),
                user.link(),
                user.full_name(),
            )))
            .await?;
            return Ok(());
        }
        _ => {
            bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                "{0} Обнуление мешка <a href='{1}'>{2}</a> получилось <b>неудачным</b>.",
                smail_warning(true),
                user.link(),
                user.full_name(),
            )))
            .await?;
            return Ok(());
        }
    };

    let (sweets, asterisks, gold, score) = unsafe {
        (
            row.try_get_by_index::<Decimal>(0)
                .unwrap_unchecked()
                .to_u32()
                .unwrap_unchecked(),
            row.try_get_by_index::<u32>(1)
                .unwrap_unchecked(),
            row.try_get_by_index::<u32>(2)
                .unwrap_unchecked(),
            row.try_get_by_index::<u32>(3)
                .unwrap_unchecked(),
        )
    };

    let mut lines = Vec::with_capacity(4);
    let mut text = format!(
        "{0} Мешок <a href='{1}'>{2}</a> был обнулён.\n<b>В мешке хранили:</b><blockquote \
         expandable>",
        smail_tick(true),
        user.link(),
        user.full_name(),
    );

    if (functions & 8) != 0 && gold > 0 {
        lines.push((
            smail_gold(true),
            plur_gold(gold)
                .vin()
                .to_string(),
        ));
    }

    if (functions & 16) != 0 && score > 0 {
        lines.push((
            smail_score(true),
            plur_score(score)
                .vin()
                .to_string(),
        ));
    }

    if (functions & 1) != 0 && sweets > 0 {
        lines.push((
            smail_sweets(true),
            plur_sweets(sweets)
                .vin()
                .to_string(),
        ));
    }

    if (functions & 2) != 0 && asterisks > 0 {
        lines.push((
            smail_asterisks(true),
            plur_asterisks(asterisks)
                .vin()
                .to_string(),
        ));
    }

    lines.sort_by_key(|(_, label)| Reverse(label.chars().count()));

    for (i, (smail, label)) in lines.iter().enumerate() {
        let sep = if i == 0 { "" } else { "\n" };
        let _ = write!(text, "{sep}{smail} {label}");
    }

    text.push_str("</blockquote>");

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    Ok(())
}

const BAG: &[u8] = "мешок".as_bytes();
const CANDY: &[u8] = "леденцы".as_bytes();
const SS: &[u8] = "зв".as_bytes();
const STARS: &[u8] = "звезды".as_bytes();
const COINS: &[u8] = "коины".as_bytes();
const GOLD: &[u8] = "голду".as_bytes();
const SCORE: &[u8] = "од".as_bytes();
