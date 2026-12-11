use crate::types::*;
use std::path::Path;
use ts_rs::TS;

pub fn export_all(dir: &Path) -> Result<(), ts_rs::ExportError> {
    Universe::export_all_to(dir)?;
    RulesState::export_all_to(dir)?;
    RiskStatus::export_all_to(dir)?;
    SizeCalc::export_all_to(dir)?;
    JournalTrade::export_all_to(dir)?;
    JournalStats::export_all_to(dir)?;
    TradeSnapshot::export_all_to(dir)?;
    UniverseDiff::export_all_to(dir)?;
    MarketBatch::export_all_to(dir)?;
    AppEvent::export_all_to(dir)?;
    Settings::export_all_to(dir)?;
    StoredMarket::export_all_to(dir)?;
    CtxBatch::export_all_to(dir)?;
    OrderDraft::export_all_to(dir)?;
    OrderPreview::export_all_to(dir)?;
    TpslPreview::export_all_to(dir)?;
    ClosePreview::export_all_to(dir)?;
    AccountInfo::export_all_to(dir)?;
    SignRequest::export_all_to(dir)?;
    HistoricOrder::export_all_to(dir)?;
    OrderResult::export_all_to(dir)?;
    IndicatorSpec::export_all_to(dir)?;
    IndicatorOut::export_all_to(dir)?;
    Alert::export_all_to(dir)?;
    PortfolioPeriod::export_all_to(dir)?;
    LedgerEntry::export_all_to(dir)?;
    FundingRow::export_all_to(dir)?;
    FundingPoint::export_all_to(dir)?;
    Fill::export_all_to(dir)?;
    UserAction::export_all_to(dir)?;
    DepositTx::export_all_to(dir)?;
    VaultInfo::export_all_to(dir)?;
    StakingState::export_all_to(dir)?;
    FundingPayment::export_all_to(dir)?;
    ProState::export_all_to(dir)?;
    AutoTemplate::export_all_to(dir)?;
    ScreenerBatch::export_all_to(dir)?;
    ScreenerFilter::export_all_to(dir)?;
    Ok(())
}
