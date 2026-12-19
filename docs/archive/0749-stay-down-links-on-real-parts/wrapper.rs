// Measurement only (issue #1215): see `link_stats`.
#[allow(clippy::too_many_arguments)]
fn stay_down_link(
    b: &mut Builder<'_>,
    input: &StrategyInput<'_>,
    stock: &dyn StockModel,
    common: &CommonParameters,
    head: &CutPoint,
    link_height: f64,
    descent_limit: Option<FeedRate>,
) -> Result<StayDown> {
    use std::sync::atomic::Ordering::Relaxed;
    let started = std::time::Instant::now();
    let counted = crate::link_stats::Counted(stock);
    let made = stay_down_link_measured(b, input, &counted, common, head, link_height, descent_limit);
    crate::link_stats::NANOS.fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
    match &made {
        Ok(StayDown::Made) => &crate::link_stats::MADE,
        Ok(StayDown::Skipped) => &crate::link_stats::SKIPPED,
        _ => &crate::link_stats::DECLINED,
    }
    .fetch_add(1, Relaxed);
    if !matches!(made, Ok(StayDown::Skipped)) && stock.left_by_earlier_operations() {
        crate::link_stats::EARLIER.fetch_add(1, Relaxed);
    }
    made
}

