use juzo_core::{
    application::{JuzoAgent, JuzoAnswer, ParseTgLink, UserIndex, UserModel},
    common::emojis::{smail_pensil, smail_tick},
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::{methods::SendMessage, types::ReplyParameters};

use super::super::*;

pub async fn delete(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if result.args.is_empty() {
        return Ok(());
    }

    // SAFETY: TBA will never return None in message.from().
    let my_ids = unsafe {
        message
            .from()
            .unwrap_unchecked()
    }
    .id;

    let Some(_) = JuzoAgent::and(&db)
        .user_ids(my_ids)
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
    let args = result.args::<4>(text);

    let (system, value, user): (&str, u16, UserModel) = match args {
        ArgsResult::Some([a1, a2, ..], 1 | 2) => {
            if let Some(link) = ParseTgLink::new(&text[a2]) {
                let Ok(found_user) = user_ind
                    .fetch_user(link)
                    .await
                else {
                    return Ok(());
                };
                (&text[a1], 1, found_user)
            } else if a2.is_empty() {
                let Some(reply) = message.reply_to_message() else {
                    return Ok(());
                };
                // SAFETY: TBA will never return None in message.from().
                (&text[a1.start..a2.end], 1, unsafe {
                    reply
                        .from()
                        .unwrap_unchecked()
                        .into()
                })
            } else {
                return Ok(());
            }
        }
        ArgsResult::Some([a1, a2, a3, a4], 3 | 4) => {
            let system = &text[a1.start..a2.end];

            if let Some(link) = ParseTgLink::new(&text[a3]) {
                let Ok(found_user) = user_ind
                    .fetch_user(link)
                    .await
                else {
                    return Ok(());
                };
                (system, 1, found_user)
            } else {
                let Ok(value) = text[a3].parse() else {
                    return Ok(());
                };
                if a4.is_empty() {
                    let Some(reply) = message.reply_to_message() else {
                        return Ok(());
                    };
                    // SAFETY: TBA will never return None in message.from().
                    (system, value, unsafe {
                        reply
                            .from()
                            .unwrap_unchecked()
                            .into()
                    })
                } else {
                    let Ok(found_user) = user_ind
                        .search_user(&text[a4])
                        .await
                    else {
                        return Ok(());
                    };
                    (system, value, found_user)
                }
            }
        }
        ArgsResult::None => unsafe { core::intrinsics::unreachable() },
        _ => return Ok(()),
    };

    let mut function = 0i16;
    let mut key = 1u64;

    for b in system
        .bytes()
        .chain(Some(b' '))
    {
        if b & 0xC0 == 0x80 {
            key = key << 5 | (b & 0x1F) as u64;
            continue;
        }
        if b == b' ' {
            function |= match key {
                1 => 0,
                IGNOR => 1,
                SPAM | ANTISPAM | AS => 2,
                _ => return Ok(()),
            };
            if function == 3 {
                break;
            }
            key = 1;
        } else if b | 1 != 0xD1 {
            return Ok(());
        }
    }

    let Ok(Some(row)) = db
        .query_one_raw(raw_sql!(
            Postgres,
            r#"
            WITH victims AS (
                SELECT x.ids, f.fn
                FROM (VALUES (1), (2)) f(fn)
                CROSS JOIN LATERAL (
                    SELECT ids
                    FROM a2
                    WHERE user_ids = {user.ids}
                    AND function = f.fn
                    AND removed >= EXTRACT(EPOCH FROM NOW()) - 172800
                    ORDER BY removed DESC
                    LIMIT NULLIF({value}::int, 0)
                ) x
                WHERE (f.fn & {function}::int) <> 0
            ),
            del AS (
                DELETE FROM a2
                USING victims v
                WHERE a2.ids = v.ids
                RETURNING v.fn
            )
            SELECT (
                LEAST(COUNT(*) FILTER (WHERE fn = 1), 32767)
                | (LEAST(COUNT(*) FILTER (WHERE fn = 2), 32767) << 16)
            )::int
            FROM del;
            "#
        ))
        .await
    else {
        return Ok(());
    };

    let packed = row
        .try_get_by_index::<i32>(0)
        .unwrap_or(0);

    if packed == 0 {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Нет ни одной пометки для удаления.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    }

    let _count_ignore = packed & 0xFFFF;
    let _count_spam = (packed >> 16) & 0xFFFF;

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
        "{0} У <a href='{1}'>{2}</a>",
        smail_tick(true),
        user.link(),
        user.full_name(),
        // plur_deleted_a(affected),
        // plur_mark(affected)
    )))
    .await?;

    let _ = bot
        .send(
            JuzoAnswer::<SendMessage>::to(&message)
                .text(format!("🗓 Вам удалили ",))
                .chat_id(user.ids.0)
                .business_connection_id_option::<&str>(None)
                .reply_parameters_option::<ReplyParameters>(None),
        )
        .await;

    Ok(())
}

const AS: u64 = 1 << 10 | 0x10 << 5 | 0x01;
const SPAM: u64 = 1 << 20 | 0x01 << 15 | 0x1F << 10 | 0x10 << 5 | 0x1C;
const IGNOR: u64 = 1 << 25 | 0x18 << 20 | 0x13 << 15 | 0x1D << 10 | 0x1E << 5;
const ANTISPAM: u64 = 1 << 40
    | 0x10 << 35
    | 0x1D << 30
    | 0x02 << 25
    | 0x18 << 20
    | 0x01 << 15
    | 0x1F << 10
    | 0x10 << 5
    | 0x1C;
