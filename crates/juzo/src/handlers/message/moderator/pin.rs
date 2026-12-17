use juzo_core::common::emojis::smail_cross;
use telers::methods::{PinChatMessage, SendMessage, UnpinChatMessage};

use super::super::*;

pub async fn yes(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    let module = ModuleChecker::new(&bot, &db);

    // SAFETY: The Command filter will not allow processing of a "None" value.
    let text = unsafe {
        message
            .text()
            .or_else(|| message.caption())
            .unwrap_unchecked()
    };
    let args = result.args::<1>(text);

    let value: i64 = match args {
        ArgsResult::Some([a1], ..) => {
            let Ok(value) = text[a1].parse() else {
                return Ok(());
            };
            value
        }
        ArgsResult::None => {
            if let Some(r) = message
                .reply_to_message()
                .filter(|r| {
                    Some(r.message_id()) != message.message_thread_id()
                        && !r
                            .is_automatic_forward()
                            .unwrap_or(false)
                })
            {
                r.message_id()
            } else {
                return Ok(());
            }
        }
        ArgsResult::Unk => return Ok(()),
    };

    let true = module
        .check::<24>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    bot.send(
        PinChatMessage::new(message.chat().id(), value)
            .business_connection_id_option(message.business_connection_id()),
    )
    .await?;

    Ok(())
}

pub async fn no(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    let module = ModuleChecker::new(&bot, &db);

    // SAFETY: The Command filter will not allow processing of a "None" value.
    let text = unsafe {
        message
            .text()
            .or_else(|| message.caption())
            .unwrap_unchecked()
    };
    let args = result.args::<1>(text);

    let value: i64 = match args {
        ArgsResult::Some([a1], ..) => {
            let Ok(value) = text[a1].parse() else {
                return Ok(());
            };
            value
        }
        ArgsResult::None => {
            if let Some(r) = message
                .reply_to_message()
                .filter(|r| {
                    Some(r.message_id()) != message.message_thread_id()
                        && !r
                            .is_automatic_forward()
                            .unwrap_or(false)
                })
            {
                r.message_id()
            } else {
                return Ok(());
            }
        }
        ArgsResult::Unk => return Ok(()),
    };

    let true = module
        .check::<24>(ModuleAccess::M(&message))
        .await
    else {
        return Ok(());
    };

    bot.send(
        UnpinChatMessage::new(message.chat().id())
            .message_id(value)
            .business_connection_id_option(message.business_connection_id()),
    )
    .await?;

    bot.send(
        JuzoAnswer::<SendMessage>::to(&message)
            .text(format!("{0} Сообщение открепленно", smail_cross(true))),
    )
    .await?;

    Ok(())
}
