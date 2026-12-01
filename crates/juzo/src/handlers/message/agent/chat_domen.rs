use juzo_core::{application::JuzoAgent, common::emojis::smail_tick};
use telers::methods::SendMessage;

use super::super::*;

pub async fn edit(
    bot: Bot,
    message: Message,
    Extension(db): Extension<DbConn>,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if result.args.is_empty() {
        return Ok(());
    };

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

    // SAFETY: The Command filter will not allow processing of a "None" value.
    let text = unsafe {
        message
            .text()
            .or_else(|| message.caption())
            .unwrap_unchecked()
    };
    let ArgsResult::Some([a1, a2], 2) = result.args::<2>(text) else {
        return Ok(());
    };

    let ru = &text[a1];
    let eng = &text[a2];

    bot.send(
        JuzoAnswer::<SendMessage>::to(&message).text(format!("{0} {ru} {eng}", smail_tick(true))),
    )
    .await?;

    Ok(())
}
