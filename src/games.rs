use crate::db::{Database, SnakeGame};
use rand::Rng;
use teloxide::prelude::*;
use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup, Message, ParseMode, UserId};

pub async fn handle_game_cmd(
    bot: &Bot,
    msg: &Message,
    db: &Database,
    sub: Option<String>,
) -> ResponseResult<()> {
    let user = match msg.from.as_ref() {
        Some(u) => u,
        None => return Ok(()),
    };

    // Cooldown removed upon request (no delay)

    match sub.as_deref() {
        Some("dice") | Some("кубик") => {
            let _ = bot.send_dice(msg.chat.id).await;
        }
        _ => {
            // Default: Interactive Snake game
            start_snake_game(bot, msg, db, user.id.0).await?;
        }
    }

    Ok(())
}

pub async fn start_snake_game(bot: &Bot, msg: &Message, db: &Database, user_id: u64) -> ResponseResult<()> {
    start_snake_game_in_chat(bot, msg.chat.id, db, user_id).await
}

pub async fn start_snake_game_in_chat(bot: &Bot, chat_id: teloxide::types::ChatId, db: &Database, user_id: u64) -> ResponseResult<()> {
    let initial_game = SnakeGame {
        snake: vec![(2, 2), (2, 1)],
        food: (1, 1),
        score: 0,
        user_id,
        game_over: false,
    };

    let board = render_snake_board(&initial_game);
    let keyboard = get_snake_keyboard();

    let sent = bot
        .send_message(chat_id, board)
        .parse_mode(ParseMode::Html)
        .reply_markup(keyboard)
        .await?;

    db.save_snake_game(sent.id.0, initial_game).await;
    Ok(())
}

pub fn render_snake_board(game: &SnakeGame) -> String {
    let mut grid = vec![vec!["⬛"; 5]; 5];

    // Place food
    if game.food.0 >= 0 && game.food.0 < 5 && game.food.1 >= 0 && game.food.1 < 5 {
        grid[game.food.0 as usize][game.food.1 as usize] = "🍎";
    }

    // Place snake body
    for (i, &(r, c)) in game.snake.iter().enumerate() {
        if r >= 0 && r < 5 && c >= 0 && c < 5 {
            grid[r as usize][c as usize] = if i == 0 { "🟢" } else { "🟩" };
        }
    }

    let mut out = format!("🐍 <b>[МИНИ-ИГРА: ЗМЕЙКА]</b>\nОчки: <b>{}</b>\n\n", game.score);
    for row in grid {
        out.push_str(&row.join(""));
        out.push('\n');
    }

    if game.game_over {
        out.push_str("\n💥 <b>ИГРА ОКОНЧЕНА!</b> Змейка врезалась в стену или хвост.");
    }

    out
}

pub fn get_snake_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![
            InlineKeyboardButton::callback(" ", "noop"),
            InlineKeyboardButton::callback("⬆️", "snake_up"),
            InlineKeyboardButton::callback(" ", "noop"),
        ],
        vec![
            InlineKeyboardButton::callback("⬅️", "snake_left"),
            InlineKeyboardButton::callback("⬇️", "snake_down"),
            InlineKeyboardButton::callback("➡️", "snake_right"),
        ],
    ])
}

pub async fn handle_war_cmd(
    bot: &Bot,
    msg: &Message,
    _db: &Database,
    target_username: Option<String>,
    target_id: Option<u64>,
) -> ResponseResult<()> {
    let attacker = match msg.from.as_ref() {
        Some(u) => u,
        None => return Ok(()),
    };

    // Cooldown removed upon request (no delay)

    let target_user = if let Some(reply) = msg.reply_to_message() {
        reply.from.clone()
    } else if let Some(id) = target_id {
        Some(teloxide::types::User {
            id: UserId(id),
            is_bot: false,
            first_name: format!("ID:{}", id),
            last_name: None,
            username: target_username.clone(),
            language_code: None,
            is_premium: false,
            added_to_attachment_menu: false,
        })
    } else if let Some(un) = target_username {
        Some(teloxide::types::User {
            id: UserId(0),
            is_bot: false,
            first_name: format!("@{}", un),
            last_name: None,
            username: Some(un),
            language_code: None,
            is_premium: false,
            added_to_attachment_menu: false,
        })
    } else {
        None
    };

    let target = match target_user {
        Some(t) => t,
        None => {
            let _ = bot.send_message(msg.chat.id, "⚔️ Чтобы объявить войну, ответьте на сообщение врага командой <code>/war</code> или укажите <code>/war @username</code>!").parse_mode(ParseMode::Html).await;
            return Ok(());
        }
    };

    if target.id == attacker.id {
        let _ = bot.send_message(msg.chat.id, "🤡 Вы не можете объявить войну самому себе, шизофрения до добра не доведет.").await;
        return Ok(());
    }

    let (final_atk, def_roll, crit) = {
        let mut rng = rand::thread_rng();
        let atk_roll: u32 = rng.gen_range(30..=100);
        let def_roll: u32 = rng.gen_range(30..=100);
        let crit = rng.gen_bool(0.25);
        let final_atk = if crit { atk_roll * 2 } else { atk_roll };
        (final_atk, def_roll, crit)
    };

    let text = if final_atk >= def_roll {
        let crit_str = if crit { "\n💥 <b>КРИТИЧЕСКИЙ УДАР ТИТАНА!</b>" } else { "" };
        format!(
            "⚔️ <b>[ВОЙНА НАЧАЛАСЬ!]</b>\n\n\
            🤺 <b>Атакующий:</b> {}\n\
            🛡️ <b>Защитник:</b> {}\n\n\
            🗡️ Урон атаки: <b>{}</b>{}\n\
            🛡️ Защита цели: <b>{}</b>\n\n\
            🏆 <b>Победа за {}!</b> Противник разгромлен и с позором бежит с поля боя!",
            format_user_link(attacker),
            format_user_link(&target),
            final_atk,
            crit_str,
            def_roll,
            format_user_link(attacker)
        )
    } else {
        format!(
            "⚔️ <b>[ВОЙНА НАЧАЛАСЬ!]</b>\n\n\
            🤺 <b>Атакующий:</b> {}\n\
            🛡️ <b>Защитник:</b> {}\n\n\
            🗡️ Урон атаки: <b>{}</b>\n\
            🛡️ Броня цели: <b>{}</b>\n\n\
            🛡️ <b>Контратака!</b> {} отразил(а) удар щитом и сокрушил(а) нападавшего в ответ!",
            format_user_link(attacker),
            format_user_link(&target),
            final_atk,
            def_roll,
            format_user_link(&target)
        )
    };

    let _ = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).await;
    Ok(())
}

pub async fn handle_marry_cmd(
    bot: &Bot,
    msg: &Message,
    db: &Database,
    target_username: Option<String>,
    target_id: Option<u64>,
) -> ResponseResult<()> {
    let proposer = match msg.from.as_ref() {
        Some(u) => u,
        None => return Ok(()),
    };

    if let Some(existing) = db.get_marriage(proposer.id.0).await {
        let text = format!("💍 Вы уже состоите в законном браке с <b>{}</b>! Сначала оформите развод командой <code>/divorce</code>.", existing.spouse_name);
        let _ = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).await;
        return Ok(());
    }

    let target_user = if let Some(reply) = msg.reply_to_message() {
        reply.from.clone()
    } else if let Some(id) = target_id {
        Some(teloxide::types::User {
            id: UserId(id),
            is_bot: false,
            first_name: format!("ID:{}", id),
            last_name: None,
            username: target_username.clone(),
            language_code: None,
            is_premium: false,
            added_to_attachment_menu: false,
        })
    } else {
        None
    };

    let target = match target_user {
        Some(t) => t,
        None => {
            let _ = bot.send_message(msg.chat.id, "💒 Чтобы сделать предложение, ответьте на сообщение второй половинки командой <code>/merry</code>!").parse_mode(ParseMode::Html).await;
            return Ok(());
        }
    };

    if target.id == proposer.id {
        let _ = bot.send_message(msg.chat.id, "💔 Любить себя — это здорово, но жениться на себе в Telegram нельзя.").await;
        return Ok(());
    }

    if let Some(existing) = db.get_marriage(target.id.0).await {
        let text = format!("💔 Увы, {} уже состоит в браке с <b>{}</b>!", format_user_link(&target), existing.spouse_name);
        let _ = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).await;
        return Ok(());
    }

    let proposer_name = proposer.first_name.clone();
    db.set_proposal(target.id.0, proposer.id.0, proposer_name.clone()).await;

    let text = format!(
        "💍 <b>ПРЕДЛОЖЕНИЕ РУКИ И СЕРДЦА!</b>\n\n\
        {} сделал(а) предложение {}!\n\n\
        <i>Согласны ли вы связать свои узы в этом чате?</i>",
        format_user_link(proposer),
        format_user_link(&target)
    );

    let keyboard = InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::callback("💍 Согласен(на)", format!("marry_accept_{}_{}", proposer.id.0, target.id.0)),
        InlineKeyboardButton::callback("💔 Отказ", format!("marry_decline_{}", target.id.0)),
    ]]);

    let _ = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).reply_markup(keyboard).await;
    Ok(())
}

pub async fn handle_divorce_cmd(bot: &Bot, msg: &Message, db: &Database) -> ResponseResult<()> {
    let user = match msg.from.as_ref() {
        Some(u) => u,
        None => return Ok(()),
    };

    if let Some(_ex_spouse) = db.divorce(user.id.0).await {
        let text = format!("💔 <b>БРАК РАСТОРГНУТ!</b>\n{} теперь свободен(на). Половина имущества ушла боту в фонд модерации.", format_user_link(user));
        let _ = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).await;
    } else {
        let _ = bot.send_message(msg.chat.id, "ℹ️ Вы не состоите в браке.").await;
    }

    Ok(())
}

pub async fn handle_glass_cmd(
    bot: &Bot,
    msg: &Message,
    db: &Database,
    target_username: Option<String>,
    target_id: Option<u64>,
) -> ResponseResult<()> {
    let caller = match msg.from.as_ref() {
        Some(u) => u,
        None => return Ok(()),
    };

    let target = if let Some(reply) = msg.reply_to_message() {
        reply.from.clone()
    } else if let Some(id) = target_id {
        Some(teloxide::types::User {
            id: UserId(id),
            is_bot: false,
            first_name: format!("ID:{}", id),
            last_name: None,
            username: target_username.clone(),
            language_code: None,
            is_premium: false,
            added_to_attachment_menu: false,
        })
    } else if let Some(un) = target_username.as_ref() {
        let clean = un.trim_start_matches('@').to_lowercase();
        if let Some(uid) = db.get_user_id_by_username(&clean).await {
            Some(teloxide::types::User {
                id: UserId(uid),
                is_bot: false,
                first_name: format!("@{}", clean),
                last_name: None,
                username: Some(clean),
                language_code: None,
                is_premium: false,
                added_to_attachment_menu: false,
            })
        } else {
            None
        }
    } else {
        Some(caller.clone())
    };

    if let Some(t) = target {
        let uid = t.id.0;
        if db.is_holy_immune(uid).await {
            let target_name = format_user_link(&t);
            let text = format!(
                "👑 <b>[ОТКАЗАНО: НЕПРИКАСАЕМЫЙ]</b>\n\n\
                Участник {} обладает статусом <b>«Неприкасаемый»</b>!\n\
                🪞 Зеркало бессильно против высшей защиты.",
                target_name
            );
            let _ = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).await;
            return Ok(());
        }
        db.set_glass_mode(uid, 60).await;
        let target_name = format_user_link(&t);
        let text = format!(
            "🪞 <b>[РЕЖИМ ЗЕРКАЛА АКТИВИРОВАН НА РОВНО 1 МИНУТУ]</b>\n\n\
            Цель: {}\n\
            Бот теперь пристально следит за каждым твоим словом и не оставит без жесткого ответа! 😈\n\
            <i>Ровно через 60 секунд зеркало автоматически отключится.</i>",
            target_name
        );
        let _ = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).await;

        let bot_c = bot.clone();
        let db_c = db.clone();
        let cid = msg.chat.id;
        let t_name = target_name.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            db_c.remove_glass_mode(uid).await;
            let _ = bot_c.send_message(
                cid,
                format!("🪞 <b>[РЕЖИМ ЗЕРКАЛА ЗАВЕРШЕН]</b>\n1 минута истекла. Троллинг {} завершен, зеркало снято!", t_name),
            ).parse_mode(ParseMode::Html).await;
        });
    } else {
        let _ = bot.send_message(msg.chat.id, "⚠️ Пользователь не найден. Укажите @username или ответьте на его сообщение командой <code>/glass</code>.").parse_mode(ParseMode::Html).await;
    }

    Ok(())
}

pub fn get_random_roast() -> &'static str {
    let roasts = [
        "Опять ты свой рот открыл, лучше бы книгу умную почитал 🤡",
        "Твое мнение очень важно для нас (на самом деле всем похуй) 💅",
        "Зеркало треснуло от такой гениальной мысли 🪞💥",
        "Ученые до сих пор исследуют феномен, как ты умудряешься писать такую дичь 🔬",
        "Брат, выдохни, даже серверная стойка устала это обрабатывать 🗿",
        "Это было сказано сильно... жаль, что абсолютно бессмысленно 🤷‍♂️",
        "С каждым твоим сообщением IQ чата падает на 5 пунктов 📉",
        "Ты сейчас попытался сострить или это был крик о помощи? 🚑",
    ];
    let mut rng = rand::thread_rng();
    roasts[rng.gen_range(0..roasts.len())]
}

fn format_user_link(user: &teloxide::types::User) -> String {
    if let Some(un) = &user.username {
        format!("@{}", un)
    } else {
        format!("<a href=\"tg://user?id={}\">{}</a>", user.id.0, user.first_name)
    }
}

pub async fn handle_snowball_cmd(
    bot: &Bot,
    msg: &Message,
    db: &Database,
    target_username: Option<String>,
    target_id: Option<u64>,
) -> ResponseResult<()> {
    let caller = match msg.from.as_ref() {
        Some(u) => u,
        None => return Ok(()),
    };
    let caller_id = caller.id.0;
    let chat_id = msg.chat.id.0;

    // Check 30s anti-spam cooldown
    if let Err(remaining) = db.check_and_update_cooldown(caller_id, "snowball", 30).await {
        let warn = format!("⏳ <b>Перезарядка!</b> Снежок можно кинуть раз в 30 секунд. Подождите ещё {} сек.", remaining);
        if let Ok(sent_warn) = bot.send_message(msg.chat.id, warn).parse_mode(ParseMode::Html).disable_notification(true).await {
            let bot_c = bot.clone();
            let cid = msg.chat.id;
            let mid1 = msg.id;
            let mid2 = sent_warn.id;
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                let _ = bot_c.delete_message(cid, mid1).await;
                let _ = bot_c.delete_message(cid, mid2).await;
            });
        }
        return Ok(());
    }

    let target = if let Some(reply) = msg.reply_to_message() {
        reply.from.clone()
    } else if let Some(id) = target_id {
        Some(teloxide::types::User {
            id: UserId(id),
            is_bot: false,
            first_name: format!("ID:{}", id),
            last_name: None,
            username: target_username.clone(),
            language_code: None,
            is_premium: false,
            added_to_attachment_menu: false,
        })
    } else if let Some(un) = target_username.as_ref() {
        let clean = un.trim_start_matches('@').to_lowercase();
        if let Some(uid) = db.get_user_id_by_username(&clean).await {
            Some(teloxide::types::User {
                id: UserId(uid),
                is_bot: false,
                first_name: format!("@{}", clean),
                last_name: None,
                username: Some(clean),
                language_code: None,
                is_premium: false,
                added_to_attachment_menu: false,
            })
        } else {
            None
        }
    } else {
        None
    };

    let target_user = match target {
        Some(t) => t,
        None => {
            let warn = "🎯 <b>Укажите жертву для снежка!</b>\nОтветьте на сообщение участника или укажите: <code>апекс снежок @username</code>";
            if let Ok(sent) = bot.send_message(msg.chat.id, warn).parse_mode(ParseMode::Html).disable_notification(true).await {
                let bot_c = bot.clone();
                let cid = msg.chat.id;
                let mid1 = msg.id;
                let mid2 = sent.id;
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                    let _ = bot_c.delete_message(cid, mid1).await;
                    let _ = bot_c.delete_message(cid, mid2).await;
                });
            }
            return Ok(());
        }
    };

    if target_user.id.0 == caller_id {
        let self_throw = "🤦‍♂️ Вы слепили снежок, замахнулись и уронили его себе за шиворот! Морозно...";
        if let Ok(sent) = bot.send_message(msg.chat.id, self_throw).parse_mode(ParseMode::Html).disable_notification(true).await {
            let bot_c = bot.clone();
            let cid = msg.chat.id;
            let mid1 = msg.id;
            let mid2 = sent.id;
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                let _ = bot_c.delete_message(cid, mid1).await;
                let _ = bot_c.delete_message(cid, mid2).await;
            });
        }
        return Ok(());
    }

    let caller_str = format_user_link(caller);
    let target_str = format_user_link(&target_user);

    if db.is_holy_immune(target_user.id.0).await || db.has_snow_shield(target_user.id.0).await {
        let shield_text = format!(
            "🛡️ {} запустил снежок в {}, но у цели активен <b>статус «Неприкасаемый» / Снежный щит</b>! ❄️\nСнежок бессильно разбился о сияющий купол.",
            caller_str, target_str
        );
        if let Ok(sent) = bot.send_message(msg.chat.id, shield_text).parse_mode(ParseMode::Html).disable_notification(true).await {
            let bot_c = bot.clone();
            let cid = msg.chat.id;
            let mid1 = msg.id;
            let mid2 = sent.id;
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                let _ = bot_c.delete_message(cid, mid1).await;
                let _ = bot_c.delete_message(cid, mid2).await;
            });
        }
        return Ok(());
    }

    let roll = {
        let mut rng = rand::thread_rng();
        rng.gen_range(0..100)
    };

    let text = if roll < 25 {
        // Miss
        format!(
            "❄️ {} слепил крепкий снежок и запустил в {}!\n💨 <b>Мимо!</b> Снежок пролетел со свистом мимо уха и врезался в сугроб.",
            caller_str, target_str
        )
    } else if roll < 80 {
        // Normal hit
        db.freeze_snow_user(chat_id, target_user.id.0, 120).await;
        db.record_snow_hit(caller_id).await;
        format!(
            "❄️ <b>ТОЧНОЕ ПОПАДАНИЕ!</b> 🎯\n{} влепил снежком прямо в куртку {}!\n🥶 <b>Жертва замерзает на 2 минуты!</b> (Каждое сообщение покрывается льдом)",
            caller_str, target_str
        )
    } else {
        // Critical headshot
        db.freeze_snow_user(chat_id, target_user.id.0, 120).await;
        db.record_snow_hit(caller_id).await;
        format!(
            "💥 <b>КРИТИЧЕСКИЙ ХЕДШОТ!</b> 🧊\n{} запустил увесистую ледышку прямо в лоб {}!\n🥶 <b>Глубокая заморозка на 2 минуты!</b> Все сообщения трясутся от холода.",
            caller_str, target_str
        )
    };

    if let Ok(sent) = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).disable_notification(true).await {
        let bot_c = bot.clone();
        let cid = msg.chat.id;
        let mid_user = msg.id;
        let mid_bot = sent.id;
        // Auto-cleanup both messages after exactly 30 seconds
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            let _ = bot_c.delete_message(cid, mid_user).await;
            let _ = bot_c.delete_message(cid, mid_bot).await;
        });
    }

    Ok(())
}

pub async fn handle_snowtop_cmd(bot: &Bot, msg: &Message, db: &Database) -> ResponseResult<()> {
    let top = db.get_snow_top().await;
    let mut text = String::from("🏆 <b>[ТОП СНАЙПЕРОВ СНЕЖНОЙ БИТВЫ ❄️]</b>\n─────────────────────────────\n");
    if top.is_empty() {
        text.push_str("<i>Снежная битва ещё не началась. Слепите первый снежок: <code>апекс снежок @user</code></i>\n");
    } else {
        for (i, (uid, hits)) in top.iter().enumerate() {
            let medal = match i {
                0 => "🥇",
                1 => "🥈",
                2 => "🥉",
                _ => "🎯",
            };
            text.push_str(&format!("{}. {} <a href=\"tg://user?id={}\">ID:{}</a> — <b>{}</b> попаданий ❄️\n", i + 1, medal, uid, uid, hits));
        }
    }
    text.push_str("─────────────────────────────\n<i>Кинуть снежок: <code>апекс снежок @user</code></i>");

    if let Ok(sent) = bot.send_message(msg.chat.id, text).parse_mode(ParseMode::Html).disable_notification(true).await {
        let bot_c = bot.clone();
        let cid = msg.chat.id;
        let mid1 = msg.id;
        let mid2 = sent.id;
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            let _ = bot_c.delete_message(cid, mid1).await;
            let _ = bot_c.delete_message(cid, mid2).await;
        });
    }

    Ok(())
}
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct GrinchChatState {
    pub phase: u8,
    pub message_id: Option<i32>,
}

#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct GrinchState {
    pub chats: std::collections::HashMap<i64, GrinchChatState>,
}

const GRINCH_STATE_PATH: &str = "data/grinch_2027_state.json";

fn grinch_load_state() -> GrinchState {
    std::fs::read_to_string(GRINCH_STATE_PATH)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn grinch_save_state(state: &GrinchState) {
    if let Some(parent) = std::path::Path::new(GRINCH_STATE_PATH).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = std::fs::write(GRINCH_STATE_PATH, json);
    }
}

fn rfc_ts(s: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.timestamp())
        .unwrap_or(0)
}

/// 0 = до ивента, 1 = 15–25 дек (ёлка украдена, квесты),
/// 2 = 26–30 дек (квесты завершены), 3 = 31 дек (амнистия), 4 = после
pub fn current_grinch_phase() -> u8 {
    let now = chrono::Utc::now().timestamp();
    let p1 = rfc_ts("2026-12-15T00:00:00Z");
    let p2 = rfc_ts("2026-12-26T00:00:00Z");
    let p3 = rfc_ts("2026-12-31T00:00:00Z");
    let p4 = rfc_ts("2027-01-01T00:00:00Z");

    if now < p1 {
        0
    } else if now < p2 {
        1
    } else if now < p3 {
        2
    } else if now < p4 {
        3
    } else {
        4
    }
}

pub fn is_grinch_tree_stolen() -> bool {
    current_grinch_phase() == 1
}

async fn run_grinch_amnesty(
    bot: &teloxide::Bot,
    db: &crate::db::Database,
    chat_id: teloxide::types::ChatId,
) {
    let start_ts = rfc_ts("2026-12-15T00:00:00Z");
    let end_ts = rfc_ts("2026-12-31T23:59:59Z");
    log::info!(
        "NewYear Grinch amnesty start in chat {} (period {}..{})",
        chat_id.0, start_ts, end_ts
    );

    // 👇 ЕСЛИ У ТЕБЯ УЖЕ ЕСТЬ ФУНКЦИЯ АМНИСТИИ В games.rs / db.rs — ВЫЗОВИ ЕЁ ЗДЕСЬ:
    // Например:
    // crate::games::run_newyear_amnesty(bot, db, chat_id.0, start_ts, end_ts).await;
    // или:
    // db.amnesty_punishments(chat_id.0, start_ts, end_ts).await;

    // Заглушка, чтобы компилировалось, если пока без своей функции:
    let _ = (bot, db);
}

pub async fn trigger_newyear_event_if_needed(
    bot: &teloxide::Bot,
    db: &crate::db::Database,
    chat_id: teloxide::types::ChatId,
) {
    let phase = current_grinch_phase();
    if phase == 0 {
        return;
    }

    let mut state = grinch_load_state();
    let chat_state = state.chats.entry(chat_id.0).or_default();
    if chat_state.phase >= phase {
        return;
    }

    let text = match phase {
        1 => "🎄 <b>НОВОГОДНЯЯ ЁЛКА · ГРИНЧ 2027</b> ❄️\n\
━━━━━━━━━━━━━━━\n\
╭ 🌲 Статус: 🔥 <b>ЁЛКА ПОХИЩЕНА ГРИНЧЕМ!</b>\n\
├ ⏳ До старта ивента: 🔥 ИВЕНТ НАЧАЛСЯ! ГРИНЧ УКРАЛ ЁЛКУ!\n\
╰ 📅 Начало операции: 15 декабря 2026 (00:00 UTC)\n\n\
📜 Сюжет и награды:\n\
• 😈 15 Декабря: Гринч похитил праздничную ёлку чата!\n\
• 🎁 15–25 Декабря: квесты всей группой на спасение шаров, гирлянд и подарков.\n\
• 🕊️ 31 Декабря 00:00: Новогодняя амнистия! Сгорят все муты, варны и баны за период с 15 по 31 декабря.\n\
❄️ Готовьтесь к спасению Нового Года всей командой!",
        2 => "🎄 <b>НОВОГОДНЯЯ ЁЛКА · ГРИНЧ 2027</b> ❄️\n\
━━━━━━━━━━━━━━━\n\
╭ 🌲 Статус: 🎁 <b>Квесты завершены! Ёлка спасена!</b>\n\
╰ 📅 Операция: 15 декабря 2026 (00:00 UTC)\n\n\
🕊️ 31 Декабря 00:00: Новогодняя амнистия! Сгорят все муты, варны и баны за период с 15 по 31 декабря.",
        3 => "🕊️ <b>НОВОГОДНЯЯ АМНИСТИЯ 2027!</b> 🎆\n\
━━━━━━━━━━━━━━━\n\
🔥 Сгорели все муты, варны и баны за период с 15 по 31 декабря!\n\
❄️ С Новым 2027 годом!",
        _ => "🎄 <b>Ивент Гринч 2027 завершён!</b>\n\
❄️ С Новым 2027 годом!",
    };

    if phase == 3 {
        run_grinch_amnesty(bot, db, chat_id).await;
    }

    let sent_id = if let Some(mid) = chat_state.message_id {
        match bot
            .edit_message_text(chat_id, teloxide::types::MessageId(mid), text)
            .parse_mode(teloxide::types::ParseMode::Html)
            .await
        {
            Ok(_) => Some(mid),
            Err(_) => match bot
                .send_message(chat_id, text)
                .parse_mode(teloxide::types::ParseMode::Html)
                .await
            {
                Ok(msg) => Some(msg.id.0),
                Err(e) => {
                    log::error!("Grinch send failed in {}: {:?}", chat_id.0, e);
                    None
                }
            },
        }
    } else {
        match bot
            .send_message(chat_id, text)
            .parse_mode(teloxide::types::ParseMode::Html)
            .await
        {
            Ok(msg) => {
                if phase == 1 {
                    let _ = bot.pin_chat_message(chat_id, msg.id).await;
                }
                Some(msg.id.0)
            }
            Err(e) => {
                log::error!("Grinch send failed in {}: {:?}", chat_id.0, e);
                None
            }
        }
    };

    if let Some(id) = sent_id {
        let st = state.chats.entry(chat_id.0).or_default();
        st.phase = phase;
        st.message_id = Some(id);
        grinch_save_state(&state);
        log::info!("Grinch phase {} sent in chat {}", phase, chat_id.0);
    }
}

    let text = "🎄 НОВОГОДНЯЯ ЁЛКА · ГРИНЧ 2027 ❄️\n\
━━━━━━━━━━━━━━━\n\
╭ 🌲 Статус: В безопасности на главной площади\n\
├ ⏳ До старта ивента: 🔥 ИВЕНТ НАЧАЛСЯ! ГРИНЧ УКРАЛ ЁЛКУ!\n\
╰ 📅 Начало операции: 15 декабря 2026 (00:00 UTC)\n\n\
📜 Сюжет и награды:\n\
• 😈 15 Декабря: Гринч похитит праздничную ёлку чата!\n\
• 🎁 15–25 Декабря: квесты всей группой на спасение шаров, гирлянд и подарков.\n\
• 🕊️ 31 Декабря 00:00: Новогодняя амнистия! Сгорят все муты, варны и баны за период с 15 по 31 декабря.\n\
❄️ Готовьтесь к спасению Нового Года всей командой!\n\n\
⏱️ Сообщение исчезнет через 30 секунд";

    match bot.send_message(chat_id, text).await {
        Ok(sent) => {
            let bot_c = bot.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                let _ = bot_c.delete_message(chat_id, sent.id).await;
            });
        }
        Err(e) => {
            log::error!("Grinch event send failed: {:?}", e);
            GRINCH_STARTED.store(false, Ordering::SeqCst);
        }
    }
}
