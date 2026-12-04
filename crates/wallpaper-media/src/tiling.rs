//! Bounded tile planning for large image sources and wide multi-monitor panoramas.
use crate::{Error, Result};

/// A single GPU-uploadable tile within a larger decoded image source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageTile {
    pub col: u32,
    pub row: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub byte_len: usize,
}

/// Deterministic tile layout bounded by both GPU texture limits and decoded-memory budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TilePlan {
    pub image_width: u32,
    pub image_height: u32,
    pub tile_axis_limit: u32,
    pub total_decoded_bytes: usize,
    pub tiles: Vec<ImageTile>,
}

/// Computes a bounded tile grid for an `image_width` x `image_height` RGBA8 source.
/// Rejects zero dimensions or totals exceeding `max_decoded_bytes` before allocating tile pixels.
pub fn plan_image_tiles(
    image_width: u32,
    image_height: u32,
    tile_axis_limit: u32,
    max_decoded_bytes: usize,
) -> Result<TilePlan> {
    if image_width == 0 || image_height == 0 || tile_axis_limit == 0 {
        return Err(Error::InvalidDimensions);
    }
    let total_pixels = (image_width as usize)
        .checked_mul(image_height as usize)
        .ok_or(Error::BudgetExceeded)?;
    let total_decoded_bytes = total_pixels.checked_mul(4).ok_or(Error::BudgetExceeded)?;
    if total_decoded_bytes > max_decoded_bytes {
        return Err(Error::BudgetExceeded);
    }

    let cols = image_width.div_ceil(tile_axis_limit);
    let rows = image_height.div_ceil(tile_axis_limit);
    let tile_count = (cols as usize)
        .checked_mul(rows as usize)
        .ok_or(Error::BudgetExceeded)?;
    if tile_count > 1024 {
        return Err(Error::BudgetExceeded);
    }

    let mut tiles = Vec::with_capacity(tile_count);
    for row in 0..rows {
        let y = row * tile_axis_limit;
        let height = (image_height - y).min(tile_axis_limit);
        for col in 0..cols {
            let x = col * tile_axis_limit;
            let width = (image_width - x).min(tile_axis_limit);
            let byte_len = (width as usize)
                .checked_mul(height as usize)
                .and_then(|px| px.checked_mul(4))
                .ok_or(Error::BudgetExceeded)?;
            tiles.push(ImageTile {
                col,
                row,
                x,
                y,
                width,
                height,
                byte_len,
            });
        }
    }

    Ok(TilePlan {
        image_width,
        image_height,
        tile_axis_limit,
        total_decoded_bytes,
        tiles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_six_monitor_panorama_into_bounded_gpu_tiles() {
        let plan = plan_image_tiles(15_360, 1440, 4096, 128 * 1024 * 1024)
            .expect("15360x1440 panorama fits within 128 MiB decoded budget");
        assert_eq!(plan.tiles.len(), 4);
        assert_eq!(plan.tiles[0].width, 4096);
        assert_eq!(plan.tiles[3].x, 12_288);
        assert_eq!(plan.tiles[3].width, 3072);
        let sum_bytes: usize = plan.tiles.iter().map(|t| t.byte_len).sum();
        assert_eq!(sum_bytes, plan.total_decoded_bytes);
    }

    #[test]
    fn rejects_image_exceeding_active_decoded_budget() {
        let err = plan_image_tiles(15_360, 1440, 4096, 64 * 1024 * 1024)
            .expect_err("must reject 88.4 MiB panorama when budget is 64 MiB");
        assert_eq!(err, Error::BudgetExceeded);
    }
}
