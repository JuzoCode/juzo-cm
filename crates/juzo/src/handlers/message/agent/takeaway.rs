use core::fmt::Write;

use juzo_core::{
    application::{JuzoAgent, JuzoAnswer, ParseTgLink, UserIndex, UserModel},
    common::{
        emojis::{smail_pensil, smail_tick},
        inflection::{plur_deleted_a, plur_mark},
    },
};
use sea_orm::{ConnectionTrait, raw_sql};
use telers::{methods::SendMessage, types::ReplyParameters};

use super::super::*;

#[allow(unreachable_code, unused_variables)]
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

    // Буду благодарен, кто сможет придумать лучше вариант этого ветвления
    // I would be grateful if anyone could come up with a better version of this branching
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
                        r.from()
                            .unwrap_unchecked()
                            .into()
                    }
                } else if message
                    .business_connection_id()
                    .is_some()
                {
                    message.chat().into()
                } else {
                    return Ok(());
                };

                if a2.is_empty() {
                    (&text[a1], 1, found_user)
                } else if let Ok(value) = text[a2].parse() {
                    (&text[a1], value, found_user)
                } else {
                    unsafe { (text.get_unchecked(a1.start..a2.end), 1, found_user) }
                }
            }
        }
        ArgsResult::Some([a1, a2, a3, ..], 3) => {
            if let Some(link) = ParseTgLink::new(&text[a3]) {
                let Ok(found_user) = user_ind
                    .fetch_user(link)
                    .await
                else {
                    return Ok(());
                };
                if let Ok(value) = text[a2].parse() {
                    (&text[a1], value, found_user)
                } else {
                    unsafe { (text.get_unchecked(a1.start..a2.end), 1, found_user) }
                }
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
                        r.from()
                            .unwrap_unchecked()
                            .into()
                    }
                } else if message
                    .business_connection_id()
                    .is_some()
                {
                    message.chat().into()
                } else {
                    return Ok(());
                };
                let Ok(value) = text[a3].parse() else {
                    return Ok(());
                };
                unsafe { (text.get_unchecked(a1.start..a2.end), value, found_user) }
            }
        }
        ArgsResult::Some([a1, a2, a3, a4], 4) => {
            let Ok(value) = text[a3].parse() else {
                return Ok(());
            };
            let Ok(found_user) = user_ind
                .search_user(&text[a4])
                .await
            else {
                return Ok(());
            };
            unsafe { (text.get_unchecked(a1.start..a2.end), value, found_user) }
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
                SELECT x.tid
                FROM (
                    SELECT fn
                    FROM (VALUES (1), (2)) v(fn)
                    WHERE (fn & {function}) <> 0
                ) f
                CROSS JOIN LATERAL (
                    SELECT ctid AS tid
                    FROM a2
                    WHERE user_ids = {user.ids}
                        AND function = f.fn
                        AND (
                            {my_ids} = 392851555 OR
                            removed >= EXTRACT(EPOCH FROM NOW())::bigint - 172800
                        )
                    ORDER BY removed DESC
                    LIMIT NULLIF({value}, 0)
                ) x
            ),
            del AS (
                DELETE FROM a2
                WHERE ctid = ANY(ARRAY(SELECT tid FROM victims))
                RETURNING function
            )
            SELECT (
                LEAST(COUNT(*) FILTER (WHERE function = 1), 32767)
                | (LEAST(COUNT(*) FILTER (WHERE function = 2), 32767) << 16)
            )::int
            FROM del
            HAVING COUNT(*) > 0;
            "#
        ))
        .await
    else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Нет ни одной пометки для удаления.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    };

    let packed = unsafe {
        row.try_get_by_index::<i32>(0)
            .unwrap_unchecked()
    };

    let ignore = (packed & 0xFFFF) as u16;
    let spam = ((packed >> 16) & 0xFFFF) as u16;

    let mut text = format!(
        "{0} У <a href='{1}'>{2}</a> ",
        smail_tick(true),
        user.link(),
        user.full_name()
    );
    let mut dm = String::from("🗓 Вам удалили ");

    match (ignore, spam) {
        // SAFETY: ¯\_(ツ)_/¯
        (0, 0) => unsafe { core::intrinsics::unreachable() },
        (i, 0) => {
            let _ = write!(
                text,
                "{0} {1} «Juzo | Ignore Command»",
                plur_deleted_a(i),
                plur_mark(i),
            );
            let _ = write!(dm, "{0} «Juzo | Ignore Command»", plur_mark(i).vin());
        }
        (0, s) => {
            let _ = write!(
                text,
                "{0} {1} «Juzo | Anti-Spam»",
                plur_deleted_a(s),
                plur_mark(s),
            );
            let _ = write!(dm, "{0} «Juzo | Anti-Spam»", plur_mark(s).vin());
        }
        (i, s) => {
            let _ = write!(
                text,
                "{0} {1} «Juzo | Anti-Spam» и {2} «Juzo | Ignore Command»",
                plur_deleted_a(s),
                plur_mark(s),
                plur_mark(i),
            );
            let _ = write!(
                dm,
                "{0} «Juzo | Anti-Spam» и {1} «Juzo | Ignore Command»",
                plur_mark(s).vin(),
                plur_mark(i).vin(),
            );
        }
    };

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(text))
        .await?;

    let _ = bot
        .send(
            JuzoAnswer::<SendMessage>::to(&message)
                .text(dm)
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
