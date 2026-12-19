mod timefmt;

use timefmt::DateTimeUtc;
use worker::*;

/// GET /hellor -> "Hello World! / I am from Rust. / current UTC date & time"
/// `/hello` is accepted as an alias (this worker is standalone; the existing
/// JS worker in ../worker owns /hello on onlinelkb.in).
#[event(fetch)]
async fn fetch(req: Request, _env: Env, _ctx: Context) -> Result<Response> {
    let path = req.path();

    match path.as_str() {
        "/hellor" | "/hellor/" | "/hello" => {
            if !matches!(req.method(), Method::Get | Method::Head) {
                return Response::error("Method not allowed", 405);
            }

            let now_millis = Date::now().as_millis();
            let now = DateTimeUtc::from_epoch_millis(now_millis);
            let body = format!(
                "Hello World!\nI am from Rust.\nCurrent date and time (UTC): {now}\nEpoch milliseconds: {now_millis}\n"
            );

            let mut res = Response::ok(body)?;
            res.headers_mut().set("Cache-Control", "no-store")?;
            Ok(res)
        }
        _ => Response::error(format!("Not found: {path}\nTry GET /hellor\n"), 404),
    }
}
