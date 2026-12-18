use laravel::OrAbort;
use laravel::config::Section;
use laravel::prelude::*;
use rpg_core::protocol::{LOOT_CHECKPOINT_SIGNATURE_HEADER, RoomReportReply, verify_room_report};

use crate::actions::{lobbies, loot};
use crate::config::rpg::Rpg;

/// Server-to-server heartbeat from a Layer 2 room; authenticated by the HMAC signature.
pub async fn store(rpg_config: Section<Rpg>, request: Request) -> laravel::Result<Json<RoomReportReply>> {
    let body = request.content().or_abort(400)?;
    let signature = request.header(LOOT_CHECKPOINT_SIGNATURE_HEADER).or_abort(401)?;

    let report = verify_room_report(
        body,
        signature,
        &rpg_config.resolved_join_token_secret(),
        laravel::now().timestamp().as_second(),
    )
    .map_err(loot::rejection)?;

    Ok(Json(lobbies::record_room_report(report).await?))
}
