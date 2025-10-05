use std::env;
use std::sync::LazyLock;

use serenity::async_trait;
use serenity::model::channel::Message;
use serenity::model::gateway::Ready;
use serenity::prelude::*;

static URL_REGEX: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"https?://\S+").expect("Invalid regex"));

fn extract_urls(source: &str) -> Vec<url::Url> {
    URL_REGEX
        .find_iter(source)
        .filter_map(|u| url::Url::parse(u.as_str()).ok())
        .collect()
}

struct Handler {
    odesli_client: odesli_rs::OdesliClient,
}

#[async_trait]
impl EventHandler for Handler {
    async fn message(&self, ctx: Context, msg: Message) {
        if msg.author.id == ctx.cache.current_user().id {
            log::info!("Ignoring message from bot");
            return;
        }

        let urls = extract_urls(&msg.content);
        if urls.is_empty() {
            return;
        }

        for u in urls {
            let Some(domain) = u.domain() else {
                continue;
            };

            let provider = match domain {
                "music.apple.com" => &odesli_rs::Platform::Spotify,
                "open.spotify.com" => &odesli_rs::Platform::AppleMusic,
                _ => continue,
            };

            log::info!("Translating URL");

            let Ok(result) = self.odesli_client.get_by_url(u.as_str()).await else {
                log::info!("No result found");
                continue;
            };

            let Some(link) = result.get_platform_url(provider) else {
                log::info!("No {provider:?} link found");
                continue;
            };

            let reply = format!("Alternative provider URL: {}", link.url);

            if let Err(why) = msg.channel_id.say(&ctx.http, reply).await {
                log::error!("Error sending message: {why:?}");
            }
        }
    }

    async fn ready(&self, _: Context, ready: Ready) {
        log::info!("{} is connected!", ready.user.name);
    }
}

#[tokio::main]
async fn main() {
    env_logger::init();

    let odesli_client = odesli_rs::ClientBuilder::default().build();
    let handler = Handler { odesli_client };

    let token = env::var("DISCORD_TOKEN").expect("Expected a token in the environment");
    let intents = GatewayIntents::GUILD_MESSAGES | GatewayIntents::MESSAGE_CONTENT;

    let mut client = Client::builder(&token, intents)
        .event_handler(handler)
        .await
        .expect("Err creating client");

    if let Err(why) = client.start().await {
        println!("Client error: {why:?}");
    }
}
