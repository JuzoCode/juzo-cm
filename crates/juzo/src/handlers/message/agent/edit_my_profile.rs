use juzo_core::{
    common::emojis::{smail_pensil, smail_tick},
    domain::UserIds,
};
use telers::{
    methods::{SendMessage, SetMyProfilePhoto},
    types::{InputFile, InputProfilePhotoStatic},
};

use super::super::*;

pub async fn yes(
    bot: Bot,
    message: Message,
    Extension(result): Extension<CommandResult>,
) -> HandlerResult<()> {
    if !result.args.is_empty() {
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

    let bytes = if let Some(photo) = message
        .photo()
        .and_then(|p| p.last())
    {
        bot.download(photo)
            .await?
            .bytes()
            .await?
    } else if let Some(document) = message.document() {
        let is_jpg = document
            .file_name
            .as_deref()
            .is_some_and(|name| {
                name.len() >= 4 && name.as_bytes()[name.len() - 4..].eq_ignore_ascii_case(b".jpg")
            });

        if !is_jpg {
            bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
                "{0} Файл должен быть в формате <code>.jpg</code>.",
                smail_pensil(true)
            )))
            .await?;
            return Ok(());
        }

        bot.download(document)
            .await?
            .bytes()
            .await?
    } else {
        bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
            "{0} Ради приличия прикрепите к сообщению <b>фотографию</b> или <b>файл</b> \
             <code>.jpg</code>.",
            smail_pensil(true)
        )))
        .await?;
        return Ok(());
    };

    bot.send(SetMyProfilePhoto::new(InputProfilePhotoStatic::new(
        InputFile::buffered(bytes),
    )))
    .await?;

    bot.send(JuzoAnswer::<SendMessage>::to(&message).text(format!(
        "{0} У Джузо была сменена аватарка в профиле",
        smail_tick(true),
    )))
    .await?;

    Ok(())
}
