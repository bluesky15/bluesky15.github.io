mod auth;
mod timefmt;

use auth::{read_session, FALLBACK_SECRET};
use timefmt::DateTimeUtc;
use worker::*;

/// GET /hellor (auth-gated, like the JS worker's /hello): without a valid
/// `lkb_session` cookie (see auth.rs) -> 302 to /login on the same origin.
/// With a valid session -> "Hello World! / I am from Rust. / current UTC
/// date & time". `/hello` is accepted as an alias on this standalone worker;
/// on onlinelkb.in the zone routes send /hello to the JS worker anyway.
#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = req.path();

    match path.as_str() {
        "/hellor" | "/hellor/" | "/hello" => {
            let now_millis = Date::now().as_millis();
            let secret = env
                .secret("SESSION_SECRET")
                .map(|s| s.to_string())
                .unwrap_or_else(|_| FALLBACK_SECRET.to_string());
            let cookie = req.headers().get("Cookie").ok().flatten();
            let Some(username) = read_session(cookie.as_deref(), &secret, now_millis) else {
                let origin = req.url()?.origin().ascii_serialization();
                return Response::redirect(Url::parse(&format!("{origin}/login"))?);
            };

            if !matches!(req.method(), Method::Get | Method::Head) {
                return Response::error("Method not allowed", 405);
            }

            let now = DateTimeUtc::from_epoch_millis(now_millis);
            let body = format!(
                "Hello World!\nI am from Rust.\nLogged in as: {username}\nCurrent date and time (UTC): {now}\nEpoch milliseconds: {now_millis}\n"
            );

            let mut res = Response::ok(body)?;
            res.headers_mut().set("Cache-Control", "no-store")?;
            Ok(res)
        }
        _ => Response::error(format!("Not found: {path}\nTry GET /hellor\n"), 404),
    }
}
