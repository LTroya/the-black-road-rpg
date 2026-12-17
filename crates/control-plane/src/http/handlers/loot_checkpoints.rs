use laravel::OrAbort;
use laravel::config::Section;
use laravel::prelude::*;
use rpg_core::protocol::{LOOT_CHECKPOINT_SIGNATURE_HEADER, verify_loot_checkpoint};
use rpg_core::registry::GameRegistry;

use crate::actions::loot::{self, CheckpointReceipt};
use crate::config::rpg::Rpg;

/// Server-to-server endpoint for Layer 2; authenticated by the HMAC signature, not a user token.
pub async fn store(
    rpg_config: Section<Rpg>,
    registry: Inject<GameRegistry>,
    request: Request,
) -> laravel::Result<Json<CheckpointReceipt>> {
    let body = request.content().or_abort(400)?;
    let signature = request.header(LOOT_CHECKPOINT_SIGNATURE_HEADER).or_abort(401)?;

    let checkpoint = verify_loot_checkpoint(
        body,
        signature,
        &rpg_config.resolved_join_token_secret(),
        laravel::now().timestamp().as_second(),
    )
    .map_err(loot::rejection)?;

    Ok(Json(loot::record(checkpoint, &registry).await?))
}
