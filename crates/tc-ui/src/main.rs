#![forbid(unsafe_code)]
// Without this, Windows opens a black console window behind the app
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod copilot;
mod coverage;
mod filing;

use copilot::{ChatMessage, HelpReturn, WELCOME, answer_help, quick_questions};
use eframe::egui;
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Shadow,
    Stroke, TextStyle, Vec2,
};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use tc_core::vault::{decrypt_return_vault, encrypt_return_vault};
use tc_core::{Currency, FxRate, Money, TaxReturnResult, WhatIfDiff};
use tc_ingest::brokerage::{BrokerageReport, CostBasisMethod, analyze_brokerage_csvs};
use tc_ingest::import_creator_csv;
#[cfg(target_arch = "wasm32")]
use tc_ingest::ocr::ingest_bytes;
#[cfg(not(target_arch = "wasm32"))]
use tc_ingest::ocr::ingest_file;
use tc_ingest::ocr::{
    DocKind, ExtractedDocument, ExtractedField, add_expense_by_category, convert_field_cents,
    parse_tax_text,
};
use tc_pdf::PdfTradeRow;
use tc_pdf::render_return_pdf_with_trades;
use tc_rules::business_2026::{
    BusinessEntityType, BusinessReturnInput2026, calculate_business_2026,
};
use tc_rules::ca_2026::{
    CaProvince, CaProvinceAllocation, CaReturnInput2026, CaSupport, calculate_ca_2026,
};
use tc_rules::cross_border::{CrossBorderInput2026, calculate_cross_border_2026};
use tc_rules::optimizer::{
    OptimizerAction, analyze_business_return, analyze_ca_return, analyze_us_return,
};
use tc_rules::retirement_2026::{
    CaPlanKind, CaRetirementAccount, UsAgeBand, UsPlanKind, UsRetirementAccount,
    summarize_ca_retirement, summarize_us_retirement,
};
use tc_rules::us_2026::{UsFilingStatus, UsReturnInput2026, calculate_us_2026};
use tc_rules::us_states_2026::{
    AdditionalStateFiling, SUPPORTED_US_STATES, StateResidencyKind, state_name_for_code,
};

const PJS_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/PlusJakartaSans-Regular.ttf");
const PJS_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/PlusJakartaSans-Medium.ttf");
const PJS_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/PlusJakartaSans-SemiBold.ttf");
const PJS_BOLD: &[u8] = include_bytes!("../../../assets/fonts/PlusJakartaSans-Bold.ttf");
const GEIST_MONO: &[u8] = include_bytes!("../../../assets/fonts/GeistMono-Medium.ttf");
const APP_ICON_RGBA_128: &[u8] = include_bytes!("../../../assets/icon_128.rgba");
const IS_WEB: bool = cfg!(target_arch = "wasm32");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeMode {
    Light,
    Dark,
}

#[derive(Clone, Copy)]
struct Palette {
    bg_canvas: Color32,
    bg_card: Color32,
    bg_card_alt: Color32,
    bg_well: Color32,
    border_subtle: Color32,
    border_strong: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    text_dim: Color32,
    accent: Color32,
    accent_bg: Color32,
    accent_fg: Color32,
    emerald: Color32,
    emerald_bg: Color32,
    emerald_fg: Color32,
    coral: Color32,
    coral_bg: Color32,
    sky_blue: Color32,
    sky_blue_bg: Color32,
    amber: Color32,
    slate_bar: Color32,
    card_shadow: Shadow,
}

impl Palette {
    const LIGHT: Self = Self {
        bg_canvas: Color32::from_rgb(245, 247, 250),
        bg_card: Color32::from_rgb(255, 255, 255),
        bg_card_alt: Color32::from_rgb(241, 245, 249),
        bg_well: Color32::from_rgb(248, 250, 252),
        border_subtle: Color32::from_rgb(226, 232, 240),
        border_strong: Color32::from_rgb(203, 213, 225),
        text_primary: Color32::from_rgb(15, 23, 42),
        text_secondary: Color32::from_rgb(71, 85, 105),
        text_dim: Color32::from_rgb(100, 116, 139),
        accent: Color32::from_rgb(224, 109, 31),
        accent_bg: Color32::from_rgb(255, 244, 235),
        accent_fg: Color32::WHITE,
        emerald: Color32::from_rgb(5, 150, 105),
        emerald_bg: Color32::from_rgb(236, 253, 245),
        emerald_fg: Color32::WHITE,
        coral: Color32::from_rgb(220, 38, 38),
        coral_bg: Color32::from_rgb(254, 242, 242),
        sky_blue: Color32::from_rgb(37, 99, 235),
        sky_blue_bg: Color32::from_rgb(239, 246, 255),
        amber: Color32::from_rgb(180, 83, 9),
        slate_bar: Color32::from_rgb(100, 116, 139),
        card_shadow: Shadow {
            offset: [0, 2],
            blur: 12,
            spread: 0,
            color: Color32::from_rgba_premultiplied(15, 23, 42, 12),
        },
    };

    const DARK: Self = Self {
        bg_canvas: Color32::from_rgb(13, 15, 20),
        bg_card: Color32::from_rgb(21, 24, 33),
        bg_card_alt: Color32::from_rgb(27, 31, 43),
        bg_well: Color32::from_rgb(15, 18, 25),
        border_subtle: Color32::from_rgb(38, 43, 56),
        border_strong: Color32::from_rgb(60, 68, 88),
        text_primary: Color32::from_rgb(242, 245, 250),
        text_secondary: Color32::from_rgb(160, 170, 189),
        text_dim: Color32::from_rgb(112, 122, 142),
        accent: Color32::from_rgb(242, 140, 60),
        accent_bg: Color32::from_rgb(46, 30, 18),
        accent_fg: Color32::from_rgb(15, 18, 24),
        emerald: Color32::from_rgb(52, 211, 153),
        emerald_bg: Color32::from_rgb(15, 43, 36),
        emerald_fg: Color32::from_rgb(10, 22, 18),
        coral: Color32::from_rgb(248, 113, 113),
        coral_bg: Color32::from_rgb(52, 22, 25),
        sky_blue: Color32::from_rgb(96, 165, 250),
        sky_blue_bg: Color32::from_rgb(19, 34, 56),
        amber: Color32::from_rgb(251, 191, 36),
        slate_bar: Color32::from_rgb(92, 102, 124),
        card_shadow: Shadow::NONE,
    };

    fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::LIGHT,
            ThemeMode::Dark => Self::DARK,
        }
    }
}

fn bold_family() -> FontFamily {
    FontFamily::Name("PjsBold".into())
}

fn semibold_family() -> FontFamily {
    FontFamily::Name("PjsSemiBold".into())
}

fn medium_family() -> FontFamily {
    FontFamily::Name("PjsMedium".into())
}

fn h1(text: impl Into<String>, pal: &Palette) -> RichText {
    RichText::new(text)
        .font(FontId::new(28.0, bold_family()))
        .color(pal.text_primary)
}

fn h2(text: impl Into<String>, pal: &Palette) -> RichText {
    RichText::new(text)
        .font(FontId::new(17.5, semibold_family()))
        .color(pal.text_primary)
}

fn semi(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, semibold_family()))
        .color(color)
}

fn med_txt(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, medium_family()))
        .color(color)
}

fn body_txt(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Proportional))
        .color(color)
}

fn mono_txt(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Monospace))
        .color(color)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingScope {
    Personal,
    Business,
    PersonalAndBusiness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CountryMode {
    Us2026,
    Ca2026,
    CrossBorder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WizardStep {
    Welcome,
    Profile,
    UploadDocs,
    BusinessCorp,
    JobIncome,
    FamilyAndKids,
    PersonalCredits,
    Investments,
    Retirement,
    SelfEmployment,
    MaximizeRefund,
    ReviewAndFile,
}

impl WizardStep {
    fn label(self) -> &'static str {
        match self {
            WizardStep::Welcome => "Start",
            WizardStep::Profile => "Profile",
            WizardStep::UploadDocs => "Upload Slips",
            WizardStep::BusinessCorp => "Business / Corp",
            WizardStep::JobIncome => "Job Income",
            WizardStep::FamilyAndKids => "Family",
            WizardStep::PersonalCredits => "Credits",
            WizardStep::Investments => "Investments",
            WizardStep::Retirement => "Retirement",
            WizardStep::SelfEmployment => "Self-Employed",
            WizardStep::MaximizeRefund => "Maximize",
            WizardStep::ReviewAndFile => "Review & File",
        }
    }
}

#[derive(Default)]
struct LifeEvents {
    has_job: bool,
    has_family: bool,
    has_personal_credits: bool,
    has_investments: bool,
    has_retirement: bool,
    has_self_employed: bool,
}

#[derive(Clone, Copy)]
enum ToastKind {
    Neutral,
    Success,
    Error,
}

/// Opens the browser's own file window and hands over each chosen file. Nothing leaves the page.
#[cfg(target_arch = "wasm32")]
fn pick_browser_files(accept: &str, on_file: impl Fn(String, Vec<u8>) + 'static) {
    use wasm_bindgen::{JsCast, closure::Closure};
    let input = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.create_element("input").ok())
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok());
    let Some(input) = input else { return };
    input.set_type("file");
    input.set_accept(accept);
    input.set_multiple(true);
    let chosen = input.clone();
    let on_change = Closure::once_into_js(move || {
        let Some(list) = chosen.files() else { return };
        let files: Vec<web_sys::File> = (0..list.length()).filter_map(|i| list.get(i)).collect();
        wasm_bindgen_futures::spawn_local(async move {
            for f in files {
                if let Ok(buf) = wasm_bindgen_futures::JsFuture::from(f.array_buffer()).await {
                    on_file(f.name(), js_sys::Uint8Array::new(&buf).to_vec());
                }
            }
        });
    });
    input.set_onchange(Some(on_change.unchecked_ref()));
    input.click();
}

fn blank_us() -> UsReturnInput2026 {
    UsReturnInput2026 {
        taxpayer_name: String::new(),
        filing_status: UsFilingStatus::Single,
        state_code: "WA".into(),
        home_state_withheld_cents: 0,
        additional_states: Vec::new(),
        wages_w2_cents: 0,
        freelance_gross_cents: 0,
        expenses: Default::default(),
        interest_dividends_cents: 0,
        long_term_cap_gains_cents: 0,
        retirement_contrib_cents: 0,
        age_band: UsAgeBand::Under50,
        retirement_accounts: Vec::new(),
        itemized_deductions_cents: 0,
        qualifying_children: 0,
        childcare_expenses_cents: 0,
        student_loan_interest_cents: 0,
        charity_donations_cents: 0,
        mortgage_interest_cents: 0,
        state_local_tax_paid_cents: 0,
        medical_expenses_cents: 0,
        foreign_tax_paid_cents: 0,
        federal_withheld_cents: 0,
        qualified_dividends_cents: 0,
        capital_loss_cents: 0,
        pension_cents: 0,
        social_security_cents: 0,
        other_income_cents: 0,
        tips_cents: 0,
        overtime_premium_cents: 0,
        car_loan_interest_cents: 0,
        se_health_insurance_cents: 0,
        college_first_four_years_cents: 0,
        college_other_cents: 0,
        medicare_withheld_cents: 0,
        other_dependents: 0,
        age_65: false,
        spouse_65: false,
        blind: false,
        spouse_blind: false,
        claimed_as_dependent: false,
        under_25: false,
    }
}

fn blank_ca() -> CaReturnInput2026 {
    CaReturnInput2026 {
        taxpayer_name: String::new(),
        province: CaProvince::BC,
        quebec_tax_transfer_cents: 0,
        multi_prov_allocations: Vec::new(),
        employment_t4_cents: 0,
        freelance_gross_cents: 0,
        expenses: Default::default(),
        eligible_dividends_cents: 0,
        other_dividends_cents: 0,
        age_65: false,
        pension_income_cents: 0,
        cpp_benefits_cents: 0,
        oas_cents: 0,
        supports: CaSupport::Nobody,
        supported_net_income_cents: 0,
        interest_dividends_cents: 0,
        capital_gains_cents: 0,
        rrsp_fhsa_contrib_cents: 0,
        noa_rrsp_limit_cents: 33_810_00,
        retirement_accounts: Vec::new(),
        childcare_expenses_cents: 0,
        charity_donations_cents: 0,
        medical_expenses_cents: 0,
        tuition_fees_cents: 0,
        student_loan_interest_cents: 0,
        foreign_tax_paid_cents: 0,
        tax_withheld_cents: 0,
    }
}

fn blank_cb() -> CrossBorderInput2026 {
    CrossBorderInput2026 {
        taxpayer_name: String::new(),
        ca_province: CaProvince::BC,
        us_filing_status: UsFilingStatus::Single,
        fx: FxRate::default(),
        us_sourced_freelance_usd_cents: 0,
        ca_sourced_income_cad_cents: 0,
        expenses_usd: Default::default(),
        rrsp_contrib_cad_cents: 0,
        us_withheld_usd_cents: 0,
        ca_withheld_cad_cents: 0,
    }
}

fn blank_biz() -> BusinessReturnInput2026 {
    BusinessReturnInput2026 {
        company_name: String::new(),
        entity: BusinessEntityType::UsCCorp1120,
        ca_province: CaProvince::BC,
        ca_schedule5_allocations: Vec::new(),
        gross_revenue_cents: 0,
        owner_salary_cents: 0,
        expenses: Default::default(),
        corporate_tax_instalments_cents: 0,
    }
}

enum BgEvent {
    #[cfg(not(target_arch = "wasm32"))]
    FilesPicked(Vec<PathBuf>),
    #[cfg(target_arch = "wasm32")]
    BytesUploaded(String, Vec<u8>),
    #[cfg(not(target_arch = "wasm32"))]
    DocScanned(Result<ExtractedDocument, String>),
    #[cfg(not(target_arch = "wasm32"))]
    BrokerageCsvLoaded(String, Vec<u8>),
    #[cfg(not(target_arch = "wasm32"))]
    VaultPicked(PathBuf),
    /// `None` when the person closed the save window without saving.
    #[cfg(not(target_arch = "wasm32"))]
    Saved(Option<Result<PathBuf, String>>),
    #[cfg(target_arch = "wasm32")]
    VaultBytesLoaded(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivePage {
    Wizard,
    Forms,
    Security,
}

struct TaxCraftApp {
    #[cfg(not(target_arch = "wasm32"))]
    egui_ctx: egui::Context,
    theme: ThemeMode,
    applied_theme: Option<ThemeMode>,
    zoom_applied: bool,
    scope: FilingScope,
    country: CountryMode,
    step: WizardStep,
    page: ActivePage,
    show_copilot: bool,
    show_multi_state: bool,
    show_multi_prov: bool,
    show_biz_sched5: bool,
    icon_tex: Option<egui::TextureHandle>,
    life: LifeEvents,
    situation: coverage::Situation,
    us: UsReturnInput2026,
    ca: CaReturnInput2026,
    cb: CrossBorderInput2026,
    biz: BusinessReturnInput2026,
    selected_line_id: Option<String>,
    docs_inbox: Vec<ExtractedDocument>,
    show_raw_ocr_idx: Option<usize>,
    brokerage_csvs: Vec<(String, Vec<u8>)>,
    brokerage: Option<BrokerageReport>,
    brokerage_applied: bool,
    // Proactive What-If Sandbox state
    sim_extra_ret_dollars: f64,
    sim_retire_rate_pct: f64,
    sim_extra_cap_gain_dollars: f64,
    sim_pension_split_dollars: f64,
    // Encrypted Local Vault (.tcreturn.enc)
    vault_passphrase: String,
    chat: Vec<ChatMessage>,
    chat_draft: String,
    toast: Option<(String, ToastKind)>,
    bg_tx: mpsc::Sender<BgEvent>,
    bg_rx: mpsc::Receiver<BgEvent>,
    scanning_busy: bool,
}

impl Default for TaxCraftApp {
    fn default() -> Self {
        let (bg_tx, bg_rx) = mpsc::channel();
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            egui_ctx: egui::Context::default(),
            theme: ThemeMode::Dark,
            applied_theme: None,
            zoom_applied: false,
            scope: FilingScope::Personal,
            country: CountryMode::Us2026,
            step: WizardStep::Welcome,
            page: ActivePage::Wizard,
            show_copilot: false,
            show_multi_state: false,
            show_multi_prov: false,
            show_biz_sched5: false,
            icon_tex: None,
            life: LifeEvents::default(),
            situation: coverage::Situation::default(),
            us: blank_us(),
            ca: blank_ca(),
            cb: blank_cb(),
            biz: blank_biz(),
            selected_line_id: Some("1040.line_16".into()),
            docs_inbox: Vec::new(),
            show_raw_ocr_idx: None,
            brokerage_csvs: Vec::new(),
            brokerage: None,
            brokerage_applied: false,
            sim_extra_ret_dollars: 5_000.0,
            sim_retire_rate_pct: 22.0,
            sim_extra_cap_gain_dollars: 0.0,
            sim_pension_split_dollars: 0.0,
            vault_passphrase: String::new(),
            chat: vec![ChatMessage {
                is_user: false,
                text: WELCOME.into(),
            }],
            chat_draft: String::new(),
            toast: Some((
                if IS_WEB {
                    "Your numbers stay on this device  •  Estimates only".into()
                } else {
                    "100% local & offline  •  Contextual step-by-step flow".into()
                },
                ToastKind::Neutral,
            )),
            bg_tx,
            bg_rx,
            scanning_busy: false,
        }
    }
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "pjs_regular".into(),
        Arc::new(FontData::from_static(PJS_REGULAR)),
    );
    fonts.font_data.insert(
        "pjs_medium".into(),
        Arc::new(FontData::from_static(PJS_MEDIUM)),
    );
    fonts.font_data.insert(
        "pjs_semibold".into(),
        Arc::new(FontData::from_static(PJS_SEMIBOLD)),
    );
    fonts
        .font_data
        .insert("pjs_bold".into(), Arc::new(FontData::from_static(PJS_BOLD)));
    fonts.font_data.insert(
        "geist_mono".into(),
        Arc::new(FontData::from_static(GEIST_MONO)),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "pjs_regular".into());

    fonts.families.insert(
        medium_family(),
        vec!["pjs_medium".into(), "pjs_regular".into()],
    );
    fonts.families.insert(
        semibold_family(),
        vec![
            "pjs_semibold".into(),
            "pjs_medium".into(),
            "pjs_regular".into(),
        ],
    );
    fonts.families.insert(
        bold_family(),
        vec![
            "pjs_bold".into(),
            "pjs_semibold".into(),
            "pjs_regular".into(),
        ],
    );
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "geist_mono".into());

    ctx.set_fonts(fonts);
}

fn apply_theme_style(ctx: &egui::Context, mode: ThemeMode) {
    let pal = Palette::for_mode(mode);
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(28.0, bold_family())),
        (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
        (
            TextStyle::Monospace,
            FontId::new(14.0, FontFamily::Monospace),
        ),
        (TextStyle::Button, FontId::new(13.8, medium_family())),
        (
            TextStyle::Small,
            FontId::new(12.5, FontFamily::Proportional),
        ),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(10.0, 9.0);
    style.spacing.button_padding = Vec2::new(13.0, 7.0);
    style.spacing.slider_width = 240.0;

    let mut v = match mode {
        ThemeMode::Light => egui::Visuals::light(),
        ThemeMode::Dark => egui::Visuals::dark(),
    };
    v.panel_fill = pal.bg_canvas;
    v.window_fill = pal.bg_card;
    v.window_corner_radius = CornerRadius::same(12);
    v.window_stroke = Stroke::new(1.0_f32, pal.border_strong);
    v.faint_bg_color = pal.bg_well;
    v.extreme_bg_color = pal.bg_well;
    v.override_text_color = Some(pal.text_primary);
    v.selection.bg_fill = pal.accent;
    v.selection.stroke = Stroke::new(1.0_f32, pal.accent);

    v.widgets.noninteractive.bg_fill = pal.bg_card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(9);

    v.widgets.inactive.bg_fill = pal.bg_well;
    v.widgets.inactive.weak_bg_fill = pal.bg_card_alt;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_strong);
    v.widgets.inactive.corner_radius = CornerRadius::same(9);

    v.widgets.open.bg_fill = pal.bg_card_alt;
    v.widgets.open.weak_bg_fill = pal.bg_card_alt;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.85));
    v.widgets.open.corner_radius = CornerRadius::same(9);

    v.widgets.hovered.bg_fill = pal.bg_card_alt;
    v.widgets.hovered.weak_bg_fill = pal.bg_card_alt;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.85));
    v.widgets.hovered.corner_radius = CornerRadius::same(9);

    v.widgets.active.bg_fill = pal.accent_bg;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    v.widgets.active.corner_radius = CornerRadius::same(9);

    style.visuals = v;
    ctx.set_style(style);
}

fn load_app_icon_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let img = egui::ColorImage::from_rgba_unmultiplied([128, 128], APP_ICON_RGBA_128);
    ctx.load_texture("taxcraft_brand_icon", img, egui::TextureOptions::LINEAR)
}

fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    let label = semi(text, 10.5, fg);
    let font = FontId::new(10.5, semibold_family());
    let text_w = ui.fonts(|f| f.layout_no_wrap(text.into(), font, fg).size().x);
    let w = text_w + 19.0;
    next_line_if_needed(ui, w);
    let fits = w <= ui.available_width();
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            let label = egui::Label::new(label);
            ui.add(if fits { label.extend() } else { label.wrap() });
        });
}

/// In a wrapping row, starts a new line when something `w` wide doesn't fit on this one.
/// egui does this by itself for plain text and buttons, but not for groups.
fn next_line_if_needed(ui: &mut egui::Ui, w: f32) {
    let left = ui.available_size_before_wrap().x;
    let at_start = left >= ui.max_rect().width() - 1.0;
    if ui.layout().main_wrap() && ui.layout().is_horizontal() && !at_start && w > left {
        ui.end_row();
    }
}

fn fitted_slider(ui: &mut egui::Ui, slider: egui::Slider<'_>) {
    next_line_if_needed(ui, 330.0);
    ui.spacing_mut().slider_width = (ui.available_width() - 90.0).clamp(100.0, 240.0);
    ui.add(slider);
}

/// Text on the left and `right_w` kept free for what's on the right, so the two never overlap.
fn split_row(
    ui: &mut egui::Ui,
    right_w: f32,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        let left_w = (ui.available_width() - right_w - ui.spacing().item_spacing.x).max(60.0);
        ui.vertical(|ui| {
            ui.set_max_width(left_w);
            ui.set_min_width(left_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            left(ui);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

fn wizard_card(ui: &mut egui::Ui, pal: &Palette, body: impl FnOnce(&mut egui::Ui)) {
    padded_card(ui, pal, 20, 14.0, body);
}

fn padded_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    pad: i8,
    gap: f32,
    body: impl FnOnce(&mut egui::Ui),
) {
    let outer_w = ui.available_width();
    egui::Frame::new()
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .shadow(pal.card_shadow)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(pad))
        .show(ui, |ui| {
            let inner_w = (outer_w - 2.0 - 2.0 * f32::from(pad)).max(200.0);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            body(ui);
        });
    ui.add_space(gap);
}

/// Opens in a new tab: in the browser, a plain link would replace the app and lose the numbers entered.
fn new_tab_link(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>, url: &str) -> egui::Response {
    ui.add(egui::Hyperlink::from_label_and_url(text, url).open_in_new_tab(true))
}

fn draw_check_dot(ui: &mut egui::Ui, bg: Color32, fg: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(15.0, 15.0), egui::Sense::hover());
    let p = ui.painter();
    p.circle_filled(rect.center(), 7.5, bg);
    let c = rect.center();
    let stroke = Stroke::new(1.8_f32, fg);
    p.line_segment(
        [
            egui::pos2(c.x - 3.2, c.y + 0.2),
            egui::pos2(c.x - 0.8, c.y + 2.6),
        ],
        stroke,
    );
    p.line_segment(
        [
            egui::pos2(c.x - 0.8, c.y + 2.6),
            egui::pos2(c.x + 3.4, c.y - 2.4),
        ],
        stroke,
    );
}

/// Side-by-side columns. egui's own version stretches the words of every wrapped line to fill the width.
fn text_columns<R>(ui: &mut egui::Ui, n: usize, body: impl FnOnce(&mut [egui::Ui]) -> R) -> R {
    ui.columns(n, |cols| {
        let left = egui::Layout::top_down(egui::Align::LEFT);
        let mut inner: Vec<egui::Ui> = cols
            .iter_mut()
            .map(|c| c.new_child(egui::UiBuilder::new().layout(left)))
            .collect();
        let out = body(&mut inner);
        for (col, ui) in cols.iter_mut().zip(&inner) {
            col.advance_cursor_after_rect(ui.min_rect());
        }
        out
    })
}

struct Tile<'a> {
    selected: bool,
    badge: &'a str,
    title: &'a str,
    subtitle: &'a str,
}

/// A row of choices, all the same height. On a phone they stack, full width. Returns the one clicked.
fn choice_tiles(ui: &mut egui::Ui, pal: &Palette, tiles: &[Tile<'_>]) -> Option<usize> {
    let mut clicked = None;
    if ui.available_width() < 540.0 {
        for (i, t) in tiles.iter().enumerate() {
            if i > 0 {
                ui.add_space(-1.0);
            }
            if choice_tile(ui, pal, t, true, 0.0) {
                clicked = Some(i);
            }
        }
        return clicked;
    }
    text_columns(ui, tiles.len(), |cols| {
        let text_w = (cols[0].available_width() - 32.0).max(110.0);
        let text_h = tiles
            .iter()
            .map(|t| {
                cols[0].fonts(|f| {
                    let title = FontId::new(15.0, semibold_family());
                    let sub = FontId::new(12.2, FontFamily::Proportional);
                    f.layout(t.title.into(), title, Color32::WHITE, text_w)
                        .size()
                        .y
                        + f.layout(t.subtitle.into(), sub, Color32::WHITE, text_w)
                            .size()
                            .y
                })
            })
            .fold(0.0, f32::max);
        for (i, t) in tiles.iter().enumerate() {
            if choice_tile(&mut cols[i], pal, t, false, text_h) {
                clicked = Some(i);
            }
        }
    });
    clicked
}

fn choice_tile(ui: &mut egui::Ui, pal: &Palette, t: &Tile<'_>, phone: bool, text_h: f32) -> bool {
    let fill = if t.selected {
        pal.accent_bg
    } else {
        pal.bg_well
    };
    let stroke = if t.selected {
        Stroke::new(2.0_f32, pal.accent)
    } else {
        Stroke::new(1.0_f32, pal.border_subtle)
    };
    let outer_w = ui.available_width();
    let text = |ui: &mut egui::Ui| {
        ui.add(egui::Label::new(semi(t.title, 15.0, pal.text_primary)).wrap());
        ui.add(egui::Label::new(body_txt(t.subtitle, 12.2, pal.text_secondary)).wrap());
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width((outer_w - 32.0).max(110.0));
            if phone {
                ui.horizontal(|ui| {
                    if t.selected {
                        draw_check_dot(ui, pal.accent, pal.accent_fg);
                    } else {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(15.0, 15.0), egui::Sense::hover());
                        let ring = Stroke::new(1.5_f32, pal.text_dim);
                        ui.painter().circle_stroke(rect.center(), 6.75, ring);
                    }
                    ui.add_space(3.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        text(ui);
                    });
                });
                return;
            }
            ui.horizontal(|ui| {
                if t.selected {
                    draw_check_dot(ui, pal.accent, pal.accent_fg);
                    pill(ui, "SELECTED", pal.accent, pal.bg_card);
                } else {
                    pill(ui, t.badge, pal.text_dim, pal.bg_card);
                }
            });
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.set_min_height(text_h + 6.0);
                text(ui);
            });
        })
        .response
        .interact(egui::Sense::click())
        .clicked()
}

fn info_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    badge: (&str, Color32, Color32),
    title: &str,
    text: &str,
) {
    egui::Frame::new()
        .fill(pal.bg_well)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            pill(ui, badge.0, badge.1, badge.2);
            ui.add_space(6.0);
            ui.add(egui::Label::new(semi(title, 14.5, pal.text_primary)).wrap());
            ui.add(egui::Label::new(body_txt(text, 12.5, pal.text_secondary)).wrap());
        });
}

/// Amounts that go with the ticked questions. Hidden boxes never keep money in the return.
fn us_question_details(
    ui: &mut egui::Ui,
    pal: &Palette,
    s: &coverage::Situation,
    us: &mut UsReturnInput2026,
) {
    if s.benefits || s.tips_overtime_car || s.student || s.spouse_or_dependant {
        ui.add_space(8.0);
        ui.separator();
    }
    if s.benefits {
        dollar_row(
            ui,
            pal,
            "Social Security",
            "SSA-1099 box 5",
            &mut us.social_security_cents,
            "$",
        );
        dollar_row(
            ui,
            pal,
            "Pensions and IRA withdrawals",
            "1099-R box 2a",
            &mut us.pension_cents,
            "$",
        );
        dollar_row(
            ui,
            pal,
            "Unemployment and other income",
            "1099-G box 1",
            &mut us.other_income_cents,
            "$",
        );
    } else {
        (
            us.social_security_cents,
            us.pension_cents,
            us.other_income_cents,
        ) = (0, 0, 0);
    }
    if s.tips_overtime_car {
        dollar_row(
            ui,
            pal,
            "Tips",
            "W-2 box 12, code TP. Already part of your wages",
            &mut us.tips_cents,
            "$",
        );
        dollar_row(
            ui,
            pal,
            "Overtime premium",
            "W-2 box 12, code TT. Only the extra half of time-and-a-half",
            &mut us.overtime_premium_cents,
            "$",
        );
        dollar_row(
            ui,
            pal,
            "Car loan interest",
            "Form 1098-VLI. New car, assembled in the US, loan from 2025 or later",
            &mut us.car_loan_interest_cents,
            "$",
        );
    } else {
        (
            us.tips_cents,
            us.overtime_premium_cents,
            us.car_loan_interest_cents,
        ) = (0, 0, 0);
    }
    if s.student {
        dollar_row(
            ui,
            pal,
            "Tuition and books, first four years",
            "Form 1098-T, for one student at least half-time",
            &mut us.college_first_four_years_cents,
            "$",
        );
        dollar_row(
            ui,
            pal,
            "Tuition, any other courses",
            "Form 1098-T. Don't repeat the amount above",
            &mut us.college_other_cents,
            "$",
        );
    } else {
        (us.college_first_four_years_cents, us.college_other_cents) = (0, 0);
    }
    if s.spouse_or_dependant {
        us.other_dependents = us.other_dependents.max(1);
        ui.horizontal(|ui| {
            ui.label(med_txt("How many people?", 14.0, pal.text_primary));
            ui.add(egui::DragValue::new(&mut us.other_dependents).range(1..=12));
        });
        ui.add(
            egui::Label::new(body_txt(
                "Don't count your spouse, or children under 17.",
                12.2,
                pal.text_dim,
            ))
            .wrap(),
        );
    } else {
        us.other_dependents = 0;
    }
}

fn styled_text_input(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    max_width: f32,
) -> egui::Response {
    let w = ui.available_width().min(max_width).max(120.0);
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .margin(Margin::symmetric(12, 8))
            .desired_width(w)
            .vertical_align(egui::Align::Center),
    )
}

/// Tells the web page something was used, with no details. The page adds one to an anonymous daily count.
fn count_event(_name: &str) {
    #[cfg(target_arch = "wasm32")]
    if let (Some(w), Ok(e)) = (web_sys::window(), web_sys::Event::new(_name)) {
        let _ = w.dispatch_event(&e);
    }
}

fn dollar_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    hint: &str,
    cents: &mut i64,
    prefix: &str,
) {
    let narrow = ui.available_width() < 430.0;
    let mut draw_input = |ui: &mut egui::Ui| {
        let mut dollars = (*cents as f64) / 100.0;
        let resp = ui.add_sized(
            [148.0, 32.0],
            egui::DragValue::new(&mut dollars)
                .speed(100.0)
                .range(0.0..=5_000_000.0)
                .prefix(prefix)
                .fixed_decimals(0),
        );
        if resp.changed() {
            *cents = (dollars * 100.0).round() as i64;
        }
    };

    if narrow {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(med_txt(label, 14.0, pal.text_primary)).wrap());
            if !hint.is_empty() {
                ui.add(egui::Label::new(body_txt(hint, 11.8, pal.text_dim)).wrap());
            }
            draw_input(ui);
        });
    } else {
        let text = |ui: &mut egui::Ui| {
            ui.label(med_txt(label, 14.5, pal.text_primary));
            if !hint.is_empty() {
                ui.label(body_txt(hint, 12.2, pal.text_dim));
            }
        };
        split_row(ui, 148.0, text, draw_input);
    }
    ui.add_space(7.0);
}

fn draw_cap_bar(ui: &mut egui::Ui, pal: &Palette, title: &str, used: Money, limit: Money) {
    let over = used.cents > limit.cents && limit.cents > 0;
    let pct = if limit.cents > 0 {
        (used.cents as f32 / limit.cents as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar_col = if over { pal.coral } else { pal.emerald };
    let amounts = format!("{used} / {limit}");
    if ui.available_width() < 430.0 {
        ui.label(semi(title, 12.5, pal.text_primary));
        ui.label(mono_txt(amounts, 12.2, bar_col));
    } else {
        let title = |ui: &mut egui::Ui| {
            ui.label(semi(title, 12.5, pal.text_primary));
        };
        split_row(ui, 200.0, title, |ui| {
            ui.label(mono_txt(amounts, 12.2, bar_col));
        });
    }
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), pal.bg_card_alt);
    if pct > 0.0 {
        let fill = egui::Rect::from_min_size(
            rect.min,
            Vec2::new((rect.width() * pct).max(4.0), rect.height()),
        );
        p.rect_filled(fill, CornerRadius::same(4), bar_col);
    }
    ui.add_space(6.0);
}

fn draw_breakdown_bar(
    ui: &mut egui::Ui,
    pal: &Palette,
    result: &TaxReturnResult,
    biz_expenses: Money,
) {
    let gross = result.gross_income.cents.max(1) as f64;
    let exp = biz_expenses.cents.max(0) as f64;
    let fed = result.federal_tax.cents.max(0) as f64;
    let reg = result.regional_tax.cents.max(0) as f64;
    let se = result.payroll_se_tax.cents.max(0) as f64;
    let take_home = (gross - exp - fed - reg - se).max(0.0);

    let segments: Vec<(&str, f64, Color32)> = vec![
        ("Take-Home", take_home, pal.emerald),
        ("Business Write-Offs", exp, pal.slate_bar),
        ("Federal Tax", fed, pal.accent),
        ("State / Prov", reg, pal.sky_blue),
        ("SE / CPP", se, pal.amber),
    ]
    .into_iter()
    .filter(|(_, v, _)| *v > 0.5)
    .collect();

    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 16.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), pal.bg_card_alt);

    let total: f64 = segments.iter().map(|(_, v, _)| *v).sum::<f64>().max(1.0);
    let mut cx = rect.left();
    for (i, (_, val, color)) in segments.iter().enumerate() {
        let w = ((val / total) * rect.width() as f64) as f32;
        let seg = egui::Rect::from_min_size(
            egui::pos2(cx, rect.top()),
            Vec2::new((w - 1.5).max(2.0), rect.height()),
        );
        let r = if i == 0 {
            CornerRadius {
                nw: 8,
                sw: 8,
                ne: 2,
                se: 2,
            }
        } else if i + 1 == segments.len() {
            CornerRadius {
                nw: 2,
                sw: 2,
                ne: 8,
                se: 8,
            }
        } else {
            CornerRadius::same(2)
        };
        painter.rect_filled(seg, r, *color);
        cx += w;
    }

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        for (name, val, color) in &segments {
            let pct = (*val / total) * 100.0;
            let text = format!("{name} {pct:.1}%");
            let font = FontId::new(12.2, FontFamily::Proportional);
            let text_w = ui.fonts(|f| f.layout_no_wrap(text.clone(), font, *color).size().x);
            next_line_if_needed(ui, text_w + 14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, *color);
                ui.label(body_txt(text, 12.2, pal.text_secondary));
            });
        }
    });
}

impl TaxCraftApp {
    /// True contextual step sequence driven strictly by Scope, Country, and selected Life Events.
    fn active_steps(&self) -> Vec<WizardStep> {
        let mut s = vec![
            WizardStep::Welcome,
            WizardStep::Profile,
            WizardStep::UploadDocs,
        ];

        if self.scope == FilingScope::Business {
            s.push(WizardStep::BusinessCorp);
            s.push(WizardStep::MaximizeRefund);
            s.push(WizardStep::ReviewAndFile);
            return s;
        }
        if self.scope == FilingScope::PersonalAndBusiness {
            s.push(WizardStep::BusinessCorp);
        }
        if self.country == CountryMode::CrossBorder {
            s.push(WizardStep::JobIncome);
            s.push(WizardStep::SelfEmployment);
            s.push(WizardStep::MaximizeRefund);
            s.push(WizardStep::ReviewAndFile);
            return s;
        }

        if self.life.has_job {
            s.push(WizardStep::JobIncome);
        }
        if self.life.has_family {
            s.push(WizardStep::FamilyAndKids);
        }
        if self.life.has_personal_credits {
            s.push(WizardStep::PersonalCredits);
        }
        if self.life.has_investments {
            s.push(WizardStep::Investments);
        }
        if self.life.has_retirement {
            s.push(WizardStep::Retirement);
        }
        if self.life.has_self_employed {
            s.push(WizardStep::SelfEmployment);
        }
        s.push(WizardStep::MaximizeRefund);
        s.push(WizardStep::ReviewAndFile);
        s
    }

    fn next_step(&self) -> Option<WizardStep> {
        let steps = self.active_steps();
        let pos = steps.iter().position(|&s| s == self.step)?;
        steps.get(pos + 1).copied()
    }

    fn prev_step(&self) -> Option<WizardStep> {
        let steps = self.active_steps();
        let pos = steps.iter().position(|&s| s == self.step)?;
        if pos == 0 {
            None
        } else {
            steps.get(pos - 1).copied()
        }
    }

    fn active_currency(&self) -> Currency {
        if self.scope == FilingScope::Business {
            if self.biz.entity == BusinessEntityType::CaCorpT2 {
                Currency::CAD
            } else {
                Currency::USD
            }
        } else {
            match self.country {
                CountryMode::Us2026 => Currency::USD,
                CountryMode::Ca2026 => Currency::CAD,
                CountryMode::CrossBorder => Currency::USD,
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn ingest_local_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        let cur = self.active_currency();
        let fx = self.cb.fx;
        let is_ca = self.country == CountryMode::Ca2026;
        let tx = self.bg_tx.clone();
        let ctx_clone = ctx.clone();
        self.scanning_busy = true;
        self.toast = Some((
            format!(
                "Scanning '{}' locally offline...",
                path.file_name().and_then(|s| s.to_str()).unwrap_or("file")
            ),
            ToastKind::Neutral,
        ));

        std::thread::spawn(move || {
            let is_csv = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("csv"))
                .unwrap_or(false);
            if is_csv {
                if let Ok(raw_bytes) = std::fs::read(&path) {
                    let head = String::from_utf8_lossy(&raw_bytes);
                    let first_line = head.lines().next().unwrap_or("").to_lowercase();
                    if first_line.contains("symbol")
                        && first_line.contains("action")
                        && first_line.contains("quantity")
                    {
                        let name = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("brokerage.csv")
                            .to_string();
                        let _ = is_ca;
                        let _ = tx.send(BgEvent::BrokerageCsvLoaded(name, raw_bytes));
                        ctx_clone.request_repaint();
                        return;
                    }
                }
            }
            let _ = tx.send(BgEvent::DocScanned(ingest_file(&path, cur, fx)));
            ctx_clone.request_repaint();
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn ingest_local_bytes(&mut self, filename: String, raw_bytes: Vec<u8>) {
        let cur = self.active_currency();
        let fx = self.cb.fx;
        let is_csv = filename.to_lowercase().ends_with(".csv");
        if is_csv {
            let head = String::from_utf8_lossy(&raw_bytes);
            let first_line = head.lines().next().unwrap_or("").to_lowercase();
            if first_line.contains("symbol")
                && first_line.contains("action")
                && first_line.contains("quantity")
            {
                self.brokerage_csvs.push((filename, raw_bytes));
                self.recompute_brokerage_portfolio();
                self.life.has_investments = true;
                self.step = WizardStep::Investments;
                return;
            }
        }
        match ingest_bytes(&filename, &raw_bytes, cur, fx) {
            Ok(doc) => {
                let is_ret = doc.kind == DocKind::RetirementReceipt;
                self.toast = Some(if doc.fields.is_empty() {
                    (
                        format!(
                            "Opened '{}', but found no box amounts. Please type them in.",
                            doc.filename
                        ),
                        ToastKind::Error,
                    )
                } else {
                    (
                        format!(
                            "Read '{}': {}, {} amounts found. Check them, then click Apply.",
                            doc.filename,
                            doc.kind.label(),
                            doc.fields.len()
                        ),
                        ToastKind::Success,
                    )
                });
                self.docs_inbox.insert(0, doc);
                if !(is_ret && self.step == WizardStep::Retirement) {
                    self.step = WizardStep::UploadDocs;
                }
            }
            Err(e) => self.toast = Some((e, ToastKind::Error)),
        }
    }

    fn pick_and_scan_files(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Always open the OS file dialog off the Wayland/UI event-loop thread so the window never freezes!
            let tx = self.bg_tx.clone();
            let ctx_clone = ctx.clone();
            self.toast = Some(("Opening native file picker...".into(), ToastKind::Neutral));
            std::thread::spawn(move || {
                if let Some(paths) = rfd::FileDialog::new()
                    .set_title("Upload Tax Slips, Brokerage CSV, or Receipt Photo (100% Local OCR)")
                    .add_filter(
                        "Tax Slips, Brokerage CSV & Receipts",
                        &[
                            "pdf", "png", "jpg", "jpeg", "webp", "tif", "tiff", "csv", "txt",
                        ],
                    )
                    .pick_files()
                {
                    let _ = tx.send(BgEvent::FilesPicked(paths));
                    ctx_clone.request_repaint();
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            let tx = self.bg_tx.clone();
            let ctx_clone = ctx.clone();
            pick_browser_files(".pdf,.csv,.txt", move |name, bytes| {
                let _ = tx.send(BgEvent::BytesUploaded(name, bytes));
                ctx_clone.request_repaint();
            });
        }
    }

    fn drain_bg_events(&mut self, ctx: &egui::Context) {
        let _ = ctx;
        while let Ok(ev) = self.bg_rx.try_recv() {
            match ev {
                #[cfg(not(target_arch = "wasm32"))]
                BgEvent::FilesPicked(paths) => {
                    for p in paths {
                        self.ingest_local_path(ctx, p);
                    }
                }
                #[cfg(target_arch = "wasm32")]
                BgEvent::BytesUploaded(name, bytes) => {
                    self.ingest_local_bytes(name, bytes);
                }
                #[cfg(not(target_arch = "wasm32"))]
                BgEvent::DocScanned(res) => {
                    self.scanning_busy = false;
                    match res {
                        Ok(doc) => {
                            let is_ret = doc.kind == DocKind::RetirementReceipt;
                            let msg = format!(
                                "Scanned '{}' via {} -> {} ({} fields). Click Apply.",
                                doc.filename,
                                doc.method,
                                doc.kind.label(),
                                doc.fields.len()
                            );
                            self.docs_inbox.insert(0, doc);
                            self.toast = Some((msg, ToastKind::Success));
                            if !(is_ret && self.step == WizardStep::Retirement) {
                                self.step = WizardStep::UploadDocs;
                            }
                        }
                        Err(e) => self.toast = Some((e, ToastKind::Error)),
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                BgEvent::BrokerageCsvLoaded(name, bytes) => {
                    self.scanning_busy = false;
                    self.brokerage_csvs.push((name, bytes));
                    self.recompute_brokerage_portfolio();
                    self.life.has_investments = true;
                    self.step = WizardStep::Investments;
                }
                #[cfg(not(target_arch = "wasm32"))]
                BgEvent::VaultPicked(path) => {
                    self.unlock_encrypted_vault(&path);
                }
                #[cfg(not(target_arch = "wasm32"))]
                BgEvent::Saved(done) => {
                    self.toast = match done {
                        Some(Ok(path)) => {
                            Some((format!("Saved to {}", path.display()), ToastKind::Success))
                        }
                        Some(Err(e)) => Some((format!("Couldn't save: {e}"), ToastKind::Error)),
                        None => Some(("Nothing was saved.".into(), ToastKind::Neutral)),
                    };
                }
                #[cfg(target_arch = "wasm32")]
                BgEvent::VaultBytesLoaded(bytes) => {
                    self.unlock_encrypted_vault_bytes(&bytes);
                }
            }
        }
    }

    fn recompute_brokerage_portfolio(&mut self) {
        if self.brokerage_csvs.is_empty() {
            self.brokerage = None;
            return;
        }
        let method = if self.country == CountryMode::Ca2026 {
            CostBasisMethod::CanadaAcbSuperficialLoss
        } else {
            CostBasisMethod::UsFifoWashSale
        };
        let slices: Vec<(&str, &[u8])> = self
            .brokerage_csvs
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        match analyze_brokerage_csvs(&slices, method, self.cb.fx) {
            Ok(rep) => {
                let msg = format!(
                    "Merged {} brokerage file(s) ({} trades): {} wash/superficial flags, Net Gain {}",
                    rep.sources.len(),
                    rep.trades_processed,
                    rep.wash_sale_count,
                    rep.total_net_gain
                );
                self.brokerage = Some(rep);
                self.brokerage_applied = false;
                self.toast = Some((msg, ToastKind::Success));
            }
            Err(e) => self.toast = Some((format!("Brokerage parse failed: {e}"), ToastKind::Error)),
        }
    }

    fn load_brokerage_bytes(&mut self, bytes: &[u8]) {
        self.brokerage_csvs
            .push(("Sample Brokerage CSV".into(), bytes.to_vec()));
        self.recompute_brokerage_portfolio();
    }

    fn load_sample_brokerage(&mut self) {
        let csv = include_str!("../../../examples/brokerage_trades_2026.csv");
        self.load_brokerage_bytes(csv.as_bytes());
    }

    fn apply_brokerage_to_return(&mut self) {
        let Some(rep) = &self.brokerage else { return };
        match self.country {
            CountryMode::Us2026 => {
                let long = rep.long_term_net_gain.cents;
                let short = rep.short_term_net_gain.cents;
                let net = long + short;
                self.us.capital_loss_cents = (-net).max(0);
                self.us.long_term_cap_gains_cents = long.min(net).max(0);
                self.us.interest_dividends_cents += short.min(net).max(0);
            }
            CountryMode::Ca2026 => {
                self.ca.capital_gains_cents = rep.total_net_gain.cents.max(0);
            }
            CountryMode::CrossBorder => {}
        }
        self.brokerage_applied = true;
        self.toast = Some((
            format!("Applied {} verified net capital gains!", rep.total_net_gain),
            ToastKind::Success,
        ));
    }

    /// A blank return follows the country of its first slip, so a T4 is never converted to US dollars.
    fn match_country_to_slip(&mut self, kind: DocKind) {
        let us_blank = self.us.wages_w2_cents == 0 && self.us.freelance_gross_cents == 0;
        let ca_blank = self.ca.employment_t4_cents == 0 && self.ca.freelance_gross_cents == 0;
        match (self.country, kind) {
            (CountryMode::Us2026, DocKind::CaT4 | DocKind::CaRl1 | DocKind::CaT5008)
                if us_blank =>
            {
                self.country = CountryMode::Ca2026;
            }
            (CountryMode::Ca2026, DocKind::UsW2 | DocKind::Us1099Nec) if ca_blank => {
                self.country = CountryMode::Us2026;
            }
            _ => {}
        }
    }

    fn apply_extracted_doc(&mut self, idx: usize) {
        let Some(doc) = self.docs_inbox.get(idx).cloned() else {
            return;
        };
        let fx = self.cb.fx;
        self.match_country_to_slip(doc.kind);
        let doc_name = doc.filename.clone();
        let target_cur = self.active_currency();

        if let Some(csv_sum) = &doc.csv_summary {
            if self.scope == FilingScope::Business {
                self.biz.gross_revenue_cents += csv_sum.freelance_gross_cents;
                self.biz.expenses.hardware_equipment_cents +=
                    csv_sum.expenses.hardware_equipment_cents;
                self.biz.expenses.software_cloud_cents += csv_sum.expenses.software_cloud_cents;
                self.biz.expenses.home_studio_cents += csv_sum.expenses.home_studio_cents;
                self.biz.expenses.contractors_cents += csv_sum.expenses.contractors_cents;
                self.biz.expenses.platform_fees_cents += csv_sum.expenses.platform_fees_cents;
                self.biz.expenses.other_cents += csv_sum.expenses.other_cents;
            } else {
                self.life.has_self_employed = true;
                match self.country {
                    CountryMode::Us2026 => {
                        self.us.freelance_gross_cents += csv_sum.freelance_gross_cents;
                        self.us.expenses.hardware_equipment_cents +=
                            csv_sum.expenses.hardware_equipment_cents;
                        self.us.expenses.software_cloud_cents +=
                            csv_sum.expenses.software_cloud_cents;
                        self.us.expenses.home_studio_cents += csv_sum.expenses.home_studio_cents;
                        self.us.expenses.contractors_cents += csv_sum.expenses.contractors_cents;
                        self.us.expenses.platform_fees_cents +=
                            csv_sum.expenses.platform_fees_cents;
                        self.us.expenses.other_cents += csv_sum.expenses.other_cents;
                    }
                    CountryMode::Ca2026 => {
                        self.ca.freelance_gross_cents += csv_sum.freelance_gross_cents;
                        self.ca.expenses.hardware_equipment_cents +=
                            csv_sum.expenses.hardware_equipment_cents;
                        self.ca.expenses.software_cloud_cents +=
                            csv_sum.expenses.software_cloud_cents;
                        self.ca.expenses.home_studio_cents += csv_sum.expenses.home_studio_cents;
                        self.ca.expenses.contractors_cents += csv_sum.expenses.contractors_cents;
                        self.ca.expenses.platform_fees_cents +=
                            csv_sum.expenses.platform_fees_cents;
                        self.ca.expenses.other_cents += csv_sum.expenses.other_cents;
                    }
                    CountryMode::CrossBorder => {
                        self.cb.us_sourced_freelance_usd_cents += csv_sum.freelance_gross_cents;
                        self.cb.expenses_usd.hardware_equipment_cents +=
                            csv_sum.expenses.hardware_equipment_cents;
                        self.cb.expenses_usd.software_cloud_cents +=
                            csv_sum.expenses.software_cloud_cents;
                        self.cb.expenses_usd.home_studio_cents +=
                            csv_sum.expenses.home_studio_cents;
                        self.cb.expenses_usd.contractors_cents +=
                            csv_sum.expenses.contractors_cents;
                        self.cb.expenses_usd.platform_fees_cents +=
                            csv_sum.expenses.platform_fees_cents;
                        self.cb.expenses_usd.other_cents += csv_sum.expenses.other_cents;
                    }
                }
            }
            if let Some(d) = self.docs_inbox.get_mut(idx) {
                d.applied = true;
            }
            self.toast = Some((
                format!("Applied CSV '{doc_name}' into your return!"),
                ToastKind::Success,
            ));
            return;
        }

        for f in &doc.fields {
            let cents = convert_field_cents(f, target_cur, fx);
            match f.key.as_str() {
                "w2.wages" | "t4.employment" => {
                    self.life.has_job = true;
                    match self.country {
                        CountryMode::Us2026 => self.us.wages_w2_cents += cents,
                        CountryMode::Ca2026 => self.ca.employment_t4_cents += cents,
                        CountryMode::CrossBorder => {
                            self.cb.ca_sourced_income_cad_cents +=
                                convert_field_cents(f, Currency::CAD, fx)
                        }
                    }
                }
                "w2.withheld" | "t4.tax_withheld" => match self.country {
                    CountryMode::Us2026 => self.us.federal_withheld_cents += cents,
                    CountryMode::Ca2026 => self.ca.tax_withheld_cents += cents,
                    CountryMode::CrossBorder => {
                        self.cb.ca_withheld_cad_cents += convert_field_cents(f, Currency::CAD, fx)
                    }
                },
                "w2.box12_401k" => {
                    self.life.has_retirement = true;
                    if self.country == CountryMode::Us2026 {
                        let inst = doc
                            .institution
                            .clone()
                            .unwrap_or_else(|| format!("W-2 Box 12 ({doc_name})"));
                        self.us.retirement_accounts.push(UsRetirementAccount {
                            institution: inst,
                            kind: UsPlanKind::Workplace401kBox12,
                            amount_cents: convert_field_cents(f, Currency::USD, fx),
                        });
                    }
                }
                "w2.box12_hsa" => {
                    self.life.has_retirement = true;
                    if self.country == CountryMode::Us2026 {
                        let inst = doc
                            .institution
                            .clone()
                            .unwrap_or_else(|| format!("W-2 Box 12W ({doc_name})"));
                        self.us.retirement_accounts.push(UsRetirementAccount {
                            institution: inst,
                            kind: UsPlanKind::HsaSelf,
                            amount_cents: convert_field_cents(f, Currency::USD, fx),
                        });
                    }
                }
                "w2.state_withheld" => {
                    if self.country == CountryMode::Us2026 {
                        self.us.home_state_withheld_cents +=
                            convert_field_cents(f, Currency::USD, fx);
                    }
                }
                "t4.rpp_box20" => {
                    self.life.has_retirement = true;
                    if self.country == CountryMode::Ca2026 {
                        self.ca.retirement_accounts.push(CaRetirementAccount {
                            institution: format!("T4 Box 20 ({doc_name})"),
                            kind: CaPlanKind::RppEmployee,
                            amount_cents: convert_field_cents(f, Currency::CAD, fx),
                        });
                    }
                }
                "t4.pa_box52" => {
                    self.life.has_retirement = true;
                    if self.country == CountryMode::Ca2026 {
                        self.ca.retirement_accounts.push(CaRetirementAccount {
                            institution: format!("T4 Box 52 PA ({doc_name})"),
                            kind: CaPlanKind::DpspEmployerPa,
                            amount_cents: convert_field_cents(f, Currency::CAD, fx),
                        });
                    }
                }
                "rl1.qc_tax" => {
                    let cad_c = convert_field_cents(f, Currency::CAD, fx);
                    if self.country == CountryMode::Ca2026 {
                        if self.ca.province == CaProvince::QC {
                            self.ca.tax_withheld_cents += cad_c;
                        } else {
                            self.ca.quebec_tax_transfer_cents += cad_c;
                        }
                    }
                }
                "t5008.cap_gain" => {
                    self.life.has_investments = true;
                    if self.country == CountryMode::Ca2026 {
                        self.ca.capital_gains_cents += convert_field_cents(f, Currency::CAD, fx);
                    }
                }
                "credit.medical" => {
                    self.life.has_personal_credits = true;
                    match self.country {
                        CountryMode::Us2026 => self.us.medical_expenses_cents += cents,
                        CountryMode::Ca2026 => self.ca.medical_expenses_cents += cents,
                        CountryMode::CrossBorder => {}
                    }
                }
                "credit.charity" => {
                    self.life.has_personal_credits = true;
                    match self.country {
                        CountryMode::Us2026 => self.us.charity_donations_cents += cents,
                        CountryMode::Ca2026 => self.ca.charity_donations_cents += cents,
                        CountryMode::CrossBorder => {}
                    }
                }
                "1099.freelance_gross" => {
                    self.life.has_self_employed = true;
                    match self.country {
                        CountryMode::Us2026 => self.us.freelance_gross_cents += cents,
                        CountryMode::Ca2026 => self.ca.freelance_gross_cents += cents,
                        CountryMode::CrossBorder => self.cb.us_sourced_freelance_usd_cents += cents,
                    }
                }
                "inv.interest_div" => {
                    self.life.has_investments = true;
                    match self.country {
                        CountryMode::Us2026 => self.us.interest_dividends_cents += cents,
                        CountryMode::Ca2026 => self.ca.interest_dividends_cents += cents,
                        CountryMode::CrossBorder => {}
                    }
                }
                "inv.ca.eligible_div" | "inv.ca.other_div" => {
                    self.life.has_investments = true;
                    if self.country == CountryMode::Ca2026 {
                        let c = convert_field_cents(f, Currency::CAD, fx);
                        if f.key == "inv.ca.eligible_div" {
                            self.ca.eligible_dividends_cents += c;
                        } else {
                            self.ca.other_dividends_cents += c;
                        }
                    }
                }
                "ret.ca.rrsp"
                | "ret.ca.group_rrsp"
                | "ret.ca.spousal_rrsp"
                | "ret.ca.fhsa"
                | "ret.ca.dpsp" => {
                    self.life.has_retirement = true;
                    let cad_c = convert_field_cents(f, Currency::CAD, fx);
                    let kind = match f.key.as_str() {
                        "ret.ca.group_rrsp" => CaPlanKind::GroupRrsp,
                        "ret.ca.spousal_rrsp" => CaPlanKind::SpousalRrsp,
                        "ret.ca.fhsa" => CaPlanKind::Fhsa,
                        "ret.ca.dpsp" => CaPlanKind::DpspEmployerPa,
                        _ => CaPlanKind::PersonalRrsp,
                    };
                    let inst = doc.institution.clone().unwrap_or_else(|| doc_name.clone());
                    if self.country == CountryMode::CrossBorder {
                        if kind != CaPlanKind::DpspEmployerPa {
                            self.cb.rrsp_contrib_cad_cents += cad_c;
                        }
                    } else {
                        self.ca.retirement_accounts.push(CaRetirementAccount {
                            institution: inst,
                            kind,
                            amount_cents: cad_c,
                        });
                    }
                }
                "ret.us.trad_ira" | "ret.us.roth_ira" | "ret.us.hsa" | "ret.us.hsa_family"
                | "ret.us.solo401k" | "ret.us.401k" => {
                    self.life.has_retirement = true;
                    let usd_c = convert_field_cents(f, Currency::USD, fx);
                    let kind = match f.key.as_str() {
                        "ret.us.roth_ira" => UsPlanKind::RothIra,
                        "ret.us.hsa" => UsPlanKind::HsaSelf,
                        "ret.us.hsa_family" => UsPlanKind::HsaFamily,
                        "ret.us.solo401k" => UsPlanKind::Solo401kSep,
                        "ret.us.401k" => UsPlanKind::Workplace401kBox12,
                        _ => UsPlanKind::TraditionalIra,
                    };
                    let inst = doc.institution.clone().unwrap_or_else(|| doc_name.clone());
                    self.us.retirement_accounts.push(UsRetirementAccount {
                        institution: inst,
                        kind,
                        amount_cents: usd_c,
                    });
                }
                "ret.contrib" => {
                    self.life.has_retirement = true;
                    match self.country {
                        CountryMode::Us2026 => self.us.retirement_contrib_cents += cents,
                        CountryMode::Ca2026 => self.ca.rrsp_fhsa_contrib_cents += cents,
                        CountryMode::CrossBorder => {
                            self.cb.rrsp_contrib_cad_cents +=
                                convert_field_cents(f, Currency::CAD, fx)
                        }
                    }
                }
                key if key.starts_with("expense.") => {
                    let cat = key.trim_start_matches("expense.");
                    if self.scope == FilingScope::Business {
                        add_expense_by_category(&mut self.biz.expenses, cat, cents);
                    } else {
                        self.life.has_self_employed = true;
                        match self.country {
                            CountryMode::Us2026 => {
                                add_expense_by_category(&mut self.us.expenses, cat, cents)
                            }
                            CountryMode::Ca2026 => {
                                add_expense_by_category(&mut self.ca.expenses, cat, cents)
                            }
                            CountryMode::CrossBorder => {
                                add_expense_by_category(&mut self.cb.expenses_usd, cat, cents)
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(d) = self.docs_inbox.get_mut(idx) {
            d.applied = true;
        }
        count_event("tc-slip");
        self.toast = Some((
            format!("Applied '{doc_name}' into your return!"),
            ToastKind::Success,
        ));
    }

    fn load_sample_creator_csv(&mut self) {
        let sample_csv = include_str!("../../../examples/creator_payouts_expenses_2026.csv");
        match self.country {
            CountryMode::Us2026 => {
                if let Ok(sum) =
                    import_creator_csv(sample_csv.as_bytes(), Currency::USD, FxRate::default())
                {
                    self.us.freelance_gross_cents = sum.freelance_gross_cents;
                    self.us.expenses = sum.expenses;
                    self.toast = Some((
                        format!("Imported {} CSV rows into Schedule C!", sum.rows_processed),
                        ToastKind::Success,
                    ));
                }
            }
            CountryMode::Ca2026 => {
                if let Ok(sum) =
                    import_creator_csv(sample_csv.as_bytes(), Currency::CAD, FxRate::default())
                {
                    self.ca.freelance_gross_cents = sum.freelance_gross_cents;
                    self.ca.expenses = sum.expenses;
                    self.toast = Some((
                        format!("Imported {} CSV rows into T2125 (CAD)!", sum.rows_processed),
                        ToastKind::Success,
                    ));
                }
            }
            CountryMode::CrossBorder => {
                if let Ok(sum) =
                    import_creator_csv(sample_csv.as_bytes(), Currency::USD, self.cb.fx)
                {
                    self.cb.us_sourced_freelance_usd_cents = sum.freelance_gross_cents;
                    self.cb.expenses_usd = sum.expenses;
                    self.toast = Some((
                        format!(
                            "Imported {} CSV rows into Cross-Border USD!",
                            sum.rows_processed
                        ),
                        ToastKind::Success,
                    ));
                }
            }
        }
    }

    fn apply_optimizer_action(&mut self, action: OptimizerAction) {
        match action {
            OptimizerAction::AddUsRetirement(c) => {
                if !self.us.retirement_accounts.is_empty() {
                    self.us.retirement_accounts.push(UsRetirementAccount {
                        institution: "Optimizer Planned Contribution".into(),
                        kind: UsPlanKind::Solo401kSep,
                        amount_cents: c,
                    });
                } else {
                    self.us.retirement_contrib_cents += c;
                }
                self.life.has_retirement = true;
                self.toast = Some((
                    format!(
                        "Applied +{} to Solo 401(k) / IRA!",
                        Money::from_cents(c, Currency::USD)
                    ),
                    ToastKind::Success,
                ));
            }
            OptimizerAction::AddCaRrsp(c) => {
                if !self.ca.retirement_accounts.is_empty() {
                    self.ca.retirement_accounts.push(CaRetirementAccount {
                        institution: "Optimizer Planned RRSP".into(),
                        kind: CaPlanKind::PersonalRrsp,
                        amount_cents: c,
                    });
                } else {
                    self.ca.rrsp_fhsa_contrib_cents += c;
                }
                self.life.has_retirement = true;
                self.toast = Some((
                    format!(
                        "Applied +{} to RRSP / FHSA!",
                        Money::from_cents(c, Currency::CAD)
                    ),
                    ToastKind::Success,
                ));
            }
            OptimizerAction::AddUsCharity(c) => {
                self.us.charity_donations_cents += c;
                self.life.has_personal_credits = true;
                self.toast = Some((
                    "Applied charitable donation simulation!".into(),
                    ToastKind::Success,
                ));
            }
            OptimizerAction::AddCaCharity(c) => {
                self.ca.charity_donations_cents += c;
                self.life.has_personal_credits = true;
                self.toast = Some((
                    "Applied charitable donation simulation!".into(),
                    ToastKind::Success,
                ));
            }
            OptimizerAction::InfoOnly => {}
        }
    }

    fn export_free_pdf(&mut self, taxpayer: &str, result: &TaxReturnResult) {
        let mut result = result.clone();
        if let Some(note) = coverage::summary(&self.coverage_gaps(&result)) {
            result.notes.insert(0, note);
        }
        let result = &result;
        let filename = match (self.scope, self.country) {
            (FilingScope::Business, _) => "taxcraft_business_2026.pdf",
            (_, CountryMode::Us2026) => "taxcraft_us_2026.pdf",
            (_, CountryMode::Ca2026) => "taxcraft_ca_2026.pdf",
            (_, CountryMode::CrossBorder) => "taxcraft_crossborder_2026.pdf",
        };
        let trades: Vec<PdfTradeRow> = self
            .brokerage
            .as_ref()
            .map(|b| {
                b.dispositions
                    .iter()
                    .map(|d| PdfTradeRow {
                        symbol: d.symbol.clone(),
                        acquired: d.acquired_date.clone(),
                        sold: d.sold_date.clone(),
                        proceeds: d.proceeds.format(),
                        basis: d.cost_basis.format(),
                        disallowed: d.disallowed_loss.format(),
                        net: d.net_gain_loss.format(),
                        flag: if d.wash_or_superficial {
                            "W".into()
                        } else {
                            String::new()
                        },
                    })
                    .collect()
            })
            .unwrap_or_default();
        let display_name = if taxpayer.trim().is_empty() {
            "Taxpayer"
        } else {
            taxpayer
        };
        let bytes = render_return_pdf_with_trades(display_name, result, &trades);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.save_as(filename, bytes);
        }
        #[cfg(target_arch = "wasm32")]
        {
            count_event("tc-pdf");
            match trigger_browser_download(filename, "application/pdf", &bytes) {
                Ok(()) => self.toast = Some((format!("Downloaded {filename}"), ToastKind::Success)),
                Err(e) => self.toast = Some((format!("Download failed: {e}"), ToastKind::Error)),
            }
        }
    }

    /// Asks where to save, then writes the file. Runs beside the app so the window stays responsive.
    #[cfg(not(target_arch = "wasm32"))]
    fn save_as(&mut self, filename: &'static str, bytes: Vec<u8>) {
        let tx = self.bg_tx.clone();
        let ctx = self.egui_ctx.clone();
        self.toast = Some(("Choose where to save it.".into(), ToastKind::Neutral));
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title("Save from TaxCraft")
                .set_file_name(filename)
                .save_file();
            let done = picked.map(|path| write_private_file(&path, &bytes).map(|()| path));
            let _ = tx.send(BgEvent::Saved(done));
            ctx.request_repaint();
        });
    }

    fn save_local_return(&mut self) {
        let (filename, json_res) = if self.scope == FilingScope::Business {
            (
                "my_business_2026.tcreturn.json",
                serde_json::to_string_pretty(&self.biz),
            )
        } else {
            match self.country {
                CountryMode::Us2026 => (
                    "my_us_2026.tcreturn.json",
                    serde_json::to_string_pretty(&self.us),
                ),
                CountryMode::Ca2026 => (
                    "my_ca_2026.tcreturn.json",
                    serde_json::to_string_pretty(&self.ca),
                ),
                CountryMode::CrossBorder => (
                    "my_crossborder_2026.tcreturn.json",
                    serde_json::to_string_pretty(&self.cb),
                ),
            }
        };
        match json_res {
            Ok(data) => {
                #[cfg(not(target_arch = "wasm32"))]
                self.save_as(filename, data.into_bytes());
                #[cfg(target_arch = "wasm32")]
                match trigger_browser_download(filename, "application/json", data.as_bytes()) {
                    Ok(()) => {
                        self.toast = Some((
                            format!("Downloaded {filename} directly from browser!"),
                            ToastKind::Success,
                        ))
                    }
                    Err(e) => {
                        self.toast = Some((format!("Download failed: {e}"), ToastKind::Error))
                    }
                }
            }
            Err(e) => self.toast = Some((format!("Serialize failed: {e}"), ToastKind::Error)),
        }
    }

    fn save_encrypted_vault(&mut self) {
        if self.vault_passphrase.len() < 4 {
            self.toast = Some((
                "Enter a passphrase (at least 4 characters) to lock your encrypted vault.".into(),
                ToastKind::Error,
            ));
            return;
        }
        let (filename, json_res) = if self.scope == FilingScope::Business {
            (
                "my_business_2026.tcreturn.enc",
                serde_json::to_vec_pretty(&self.biz),
            )
        } else {
            match self.country {
                CountryMode::Us2026 => (
                    "my_us_2026.tcreturn.enc",
                    serde_json::to_vec_pretty(&self.us),
                ),
                CountryMode::Ca2026 => (
                    "my_ca_2026.tcreturn.enc",
                    serde_json::to_vec_pretty(&self.ca),
                ),
                CountryMode::CrossBorder => (
                    "my_crossborder_2026.tcreturn.enc",
                    serde_json::to_vec_pretty(&self.cb),
                ),
            }
        };
        match json_res {
            Ok(plain) => match encrypt_return_vault(&plain, &self.vault_passphrase) {
                Ok(enc) => {
                    #[cfg(not(target_arch = "wasm32"))]
                    self.save_as(filename, enc);
                    #[cfg(target_arch = "wasm32")]
                    match trigger_browser_download(filename, "application/octet-stream", &enc) {
                        Ok(()) => {
                            self.toast = Some((
                                format!("Downloaded Argon2id + AES-256-GCM vault ({filename})!"),
                                ToastKind::Success,
                            ))
                        }
                        Err(e) => {
                            self.toast = Some((format!("Download failed: {e}"), ToastKind::Error))
                        }
                    }
                }
                Err(e) => self.toast = Some((format!("Encryption failed: {e}"), ToastKind::Error)),
            },
            Err(e) => self.toast = Some((format!("Serialize failed: {e}"), ToastKind::Error)),
        }
    }

    fn pick_encrypted_vault(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let tx = self.bg_tx.clone();
            let ctx_clone = ctx.clone();
            std::thread::spawn(move || {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Open Encrypted TaxCraft Vault (.tcreturn.enc)")
                    .add_filter("TaxCraft Encrypted Vault", &["enc"])
                    .pick_file()
                {
                    let _ = tx.send(BgEvent::VaultPicked(path));
                    ctx_clone.request_repaint();
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            let tx = self.bg_tx.clone();
            let ctx_clone = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(file) = rfd::AsyncFileDialog::new()
                    .add_filter("TaxCraft Encrypted Vault", &["enc"])
                    .pick_file()
                    .await
                {
                    let bytes = file.read().await;
                    let _ = tx.send(BgEvent::VaultBytesLoaded(bytes));
                    ctx_clone.request_repaint();
                }
            });
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn unlock_encrypted_vault(&mut self, path: &PathBuf) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.toast = Some((format!("Cannot read vault: {e}"), ToastKind::Error));
                return;
            }
        };
        self.unlock_encrypted_vault_bytes(&bytes);
    }

    fn unlock_encrypted_vault_bytes(&mut self, bytes: &[u8]) {
        let plain = match decrypt_return_vault(bytes, &self.vault_passphrase) {
            Ok(p) => p,
            Err(e) => {
                self.toast = Some((e, ToastKind::Error));
                return;
            }
        };
        if let Ok(ca) = serde_json::from_slice::<CaReturnInput2026>(&plain) {
            if ca.employment_t4_cents > 0
                || ca.tax_withheld_cents > 0
                || !ca.taxpayer_name.is_empty()
            {
                self.ca = ca;
                self.country = CountryMode::Ca2026;
                self.scope = FilingScope::Personal;
                self.toast = Some((
                    "Unlocked encrypted Canada 2026 vault!".into(),
                    ToastKind::Success,
                ));
                return;
            }
        }
        if let Ok(us) = serde_json::from_slice::<UsReturnInput2026>(&plain) {
            self.us = us;
            self.situation = coverage::Situation::from_us(&self.us);
            self.country = CountryMode::Us2026;
            self.scope = FilingScope::Personal;
            self.toast = Some((
                "Unlocked encrypted US 2026 vault!".into(),
                ToastKind::Success,
            ));
        } else {
            self.toast = Some((
                "Vault decrypted, but JSON schema was unrecognized.".into(),
                ToastKind::Error,
            ));
        }
    }

    fn help_return(&self) -> HelpReturn<'_> {
        match self.country {
            CountryMode::Us2026 => HelpReturn::Us(&self.us),
            CountryMode::Ca2026 => HelpReturn::Ca(&self.ca),
            CountryMode::CrossBorder => HelpReturn::CrossBorder,
        }
    }

    fn ask_copilot(&mut self, question: String, active_res: &TaxReturnResult) {
        let trimmed = question.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.chat.push(ChatMessage {
            is_user: true,
            text: trimmed.clone(),
        });
        let reply = answer_help(
            &trimmed,
            &self.help_return(),
            active_res,
            self.brokerage.as_ref(),
        );
        self.chat.push(ChatMessage {
            is_user: false,
            text: reply,
        });
    }

    /// What this particular return leaves out. Empty when TaxCraft covers everything in it.
    fn coverage_gaps(&self, res: &TaxReturnResult) -> Vec<coverage::Gap> {
        let mut gaps = match (self.scope, self.country) {
            (FilingScope::Business, _) => return coverage::unchecked("Business returns"),
            (_, CountryMode::CrossBorder) => coverage::unchecked("Cross-border returns"),
            (_, CountryMode::Us2026) => coverage::us_gaps(&self.us, res, &self.situation),
            (_, CountryMode::Ca2026) => coverage::ca_gaps(&self.ca, res, &self.situation),
        };
        if self.scope == FilingScope::PersonalAndBusiness {
            gaps.extend(coverage::unchecked("Business returns"));
        }
        gaps
    }

    fn questions_answered(&self) -> bool {
        match self.country {
            CountryMode::Ca2026 => coverage::ca_answered(&self.ca, &self.situation),
            CountryMode::Us2026 => coverage::us_answered(&self.us, &self.situation),
            _ => self.situation.answered(),
        }
    }

    fn render_coverage(&mut self, ui: &mut egui::Ui, pal: &Palette, res: &TaxReturnResult) {
        let gaps = self.coverage_gaps(res);
        if gaps.is_empty() {
            if res.gross_income.cents > 0 {
                ui.add(egui::Label::new(body_txt("This is an estimate. Check it against your slips before you file. E-File is coming in 2027.", 13.0, pal.text_secondary)).wrap());
                ui.add_space(12.0);
            }
            return;
        }
        let mut open_profile = false;
        wizard_card(ui, pal, |ui| {
            ui.label(h2("Check these before you file", pal));
            ui.add(
                egui::Label::new(body_txt(
                    "These could change the numbers on your return:",
                    13.0,
                    pal.text_secondary,
                ))
                .wrap(),
            );
            ui.add_space(6.0);
            for g in &gaps {
                ui.add(egui::Label::new(semi(g.title, 13.5, pal.text_primary)).wrap());
                ui.add(egui::Label::new(body_txt(&g.detail, 13.0, pal.text_secondary)).wrap());
                ui.add_space(6.0);
            }
            if self.country != CountryMode::CrossBorder
                && self.scope != FilingScope::Business
                && !self.questions_answered()
            {
                open_profile = ui.button("Answer the quick questions").clicked();
            }
            ui.add(
                egui::Label::new(body_txt(
                    "Everything here is an estimate. E-File is coming in 2027.",
                    12.0,
                    pal.text_dim,
                ))
                .wrap(),
            );
        });
        ui.add_space(12.0);
        if open_profile {
            self.page = ActivePage::Wizard;
            self.step = WizardStep::Profile;
        }
    }

    fn filing_guides(&self) -> Vec<filing::Guide> {
        let mut out = Vec::new();
        if self.scope != FilingScope::Business {
            if self.country != CountryMode::Us2026 {
                let province = if self.country == CountryMode::CrossBorder {
                    self.cb.ca_province
                } else {
                    self.ca.province
                };
                out.push(filing::canada(
                    province.name(),
                    province == CaProvince::QC,
                    self.life.has_self_employed || self.country == CountryMode::CrossBorder,
                ));
            }
            if self.country != CountryMode::Ca2026 {
                let mut states = Vec::new();
                if self.country == CountryMode::Us2026 {
                    states.push(self.us.state_code.clone());
                    states.extend(
                        self.us
                            .additional_states
                            .iter()
                            .map(|a| a.state_code.clone()),
                    );
                    states.dedup();
                }
                let states: Vec<_> = states
                    .into_iter()
                    .map(|c| (c.clone(), state_name_for_code(&c).to_string()))
                    .collect();
                out.push(filing::united_states(&states));
            }
        }
        if self.scope != FilingScope::Personal {
            out.push(filing::corporation(self.biz.entity));
        }
        out
    }

    fn render_filing_guide(&self, ui: &mut egui::Ui, pal: &Palette) {
        wizard_card(ui, pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(h2("How to file your return", pal));
                pill(ui, "E-FILE COMING IN 2027", pal.accent, pal.accent_bg);
            });
            ui.add(
                egui::Label::new(body_txt(
                    "TaxCraft works out your numbers, and you send the return yourself. The TaxCraft PDF is your worksheet. It isn't an official form, so don't mail it in. Don't wait for E-File to send your 2026 return: it's due in spring 2027.",
                    13.0,
                    pal.text_secondary,
                ))
                .wrap(),
            );
            for guide in self.filing_guides() {
                ui.add_space(12.0);
                ui.add(egui::Label::new(semi(guide.title, 15.5, pal.text_primary)).wrap());
                ui.add(egui::Label::new(semi(guide.deadline, 13.0, pal.accent)).wrap());
                for (way, steps) in &guide.ways {
                    ui.add_space(8.0);
                    ui.label(semi(*way, 13.5, pal.emerald));
                    for (i, step) in steps.iter().enumerate() {
                        ui.add_space(2.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(semi(format!("{}.", i + 1), 13.0, pal.text_dim));
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.add(
                                    egui::Label::new(body_txt(&step.text, 13.0, pal.text_primary))
                                        .wrap(),
                                );
                                if let Some((label, url)) = step.link {
                                    new_tab_link(ui, semi(label, 13.0, pal.sky_blue), url)
                                        .on_hover_text(url);
                                }
                            });
                        });
                    }
                }
            }
        });
    }

    fn render_quick_questions(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let us = self.country == CountryMode::Us2026;
        let s = &mut self.situation;
        let ca = &mut self.ca;
        let fed = &mut self.us;
        let joint = fed.filing_status == UsFilingStatus::MarriedFilingJointly;
        ui.add_space(12.0);
        wizard_card(ui, pal, |ui| {
            ui.label(h2("Does any of this apply to you?", pal));
            let why = if us {
                "These change your deductions and credits."
            } else {
                "This adds the credits you can claim, and tells you if something is missing."
            };
            ui.add(egui::Label::new(body_txt(why, 12.5, pal.text_dim)).wrap());
            ui.add_space(8.0);
            let mut supports = ca.supports != CaSupport::Nobody;
            let mut questions: Vec<(&str, &mut bool)> = if us {
                let mut v = vec![
                    ("I was under 25 on December 31, 2026", &mut fed.under_25),
                    ("I was born before January 2, 1962", &mut fed.age_65),
                ];
                if joint {
                    v.push((
                        "My spouse was born before January 2, 1962",
                        &mut fed.spouse_65,
                    ));
                }
                v.push(("I'm legally blind", &mut fed.blind));
                if joint {
                    v.push(("My spouse is legally blind", &mut fed.spouse_blind));
                }
                v.push((
                    "Someone else can claim me as a dependent",
                    &mut fed.claimed_as_dependent,
                ));
                v.push((
                    "I got Social Security, a pension or unemployment",
                    &mut s.benefits,
                ));
                v.push((
                    "I support a parent, an adult or a child 17 or older",
                    &mut s.spouse_or_dependant,
                ));
                v
            } else {
                vec![
                    ("I was 65 or older on December 31, 2026", &mut ca.age_65),
                    (
                        "I support a spouse or dependant with little income",
                        &mut supports,
                    ),
                ]
            };
            questions.push((
                if us {
                    "I retired on permanent disability"
                } else {
                    "I have a disability"
                },
                &mut s.disability,
            ));
            if us {
                questions.push(("I paid college tuition", &mut s.student));
                questions.push((
                    "I had tips, overtime or a new car loan",
                    &mut s.tips_overtime_car,
                ));
                questions.push(("I pay city or local income tax", &mut s.local_tax));
                questions.push((
                    "I had health insurance from HealthCare.gov or my state's marketplace",
                    &mut s.marketplace,
                ));
            }
            let mut picked = false;
            for (label, value) in questions {
                picked |= ui.checkbox(value, label).changed() && *value;
            }
            if picked {
                s.none_apply = false;
            }
            if ui.checkbox(&mut s.none_apply, "None of these").changed() && s.none_apply {
                *s = coverage::Situation {
                    none_apply: true,
                    ..Default::default()
                };
                if us {
                    (fed.under_25, fed.age_65, fed.spouse_65) = (false, false, false);
                    (fed.blind, fed.spouse_blind) = (false, false);
                    fed.claimed_as_dependent = false;
                } else {
                    ca.age_65 = false;
                    supports = false;
                }
            }
            if us {
                us_question_details(ui, pal, s, fed);
                return;
            }
            match (supports, ca.supports) {
                (true, CaSupport::Nobody) => ca.supports = CaSupport::Spouse,
                (false, _) => (ca.supports, ca.supported_net_income_cents) = (CaSupport::Nobody, 0),
                _ => {}
            }
            // Hidden boxes must never keep income in the return
            if !ca.age_65 {
                (ca.pension_income_cents, ca.cpp_benefits_cents, ca.oas_cents) = (0, 0, 0);
            }
            if supports {
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(
                        &mut ca.supports,
                        CaSupport::Spouse,
                        "Spouse or common-law partner",
                    );
                    ui.radio_value(
                        &mut ca.supports,
                        CaSupport::EligibleDependant,
                        "Dependant, and I have no spouse",
                    );
                });
                if ca.supports == CaSupport::EligibleDependant {
                    ui.add(egui::Label::new(body_txt("They must live with you and be your child under 18, your parent or grandparent, or a relative with an infirmity.", 12.2, pal.text_dim)).wrap());
                }
                dollar_row(
                    ui,
                    pal,
                    "Their net income for 2026",
                    "Line 23600 of their return. Enter 0 if they had none.",
                    &mut ca.supported_net_income_cents,
                    "CA$",
                );
                ui.add(
                    egui::Label::new(body_txt(
                        "Caregiver credits and credits transferred from a spouse aren't included.",
                        12.2,
                        pal.text_dim,
                    ))
                    .wrap(),
                );
            }
            if ca.age_65 {
                ui.add_space(8.0);
                ui.separator();
                dollar_row(
                    ui,
                    pal,
                    "Pension or RRIF income",
                    "T4A box 016, T4RIF box 16",
                    &mut ca.pension_income_cents,
                    "CA$",
                );
                dollar_row(
                    ui,
                    pal,
                    "CPP or QPP benefits",
                    "T4A(P) box 20",
                    &mut ca.cpp_benefits_cents,
                    "CA$",
                );
                dollar_row(
                    ui,
                    pal,
                    "Old Age Security",
                    "T4A(OAS) box 18",
                    &mut ca.oas_cents,
                    "CA$",
                );
                dollar_row(
                    ui,
                    pal,
                    "Income tax deducted",
                    "Total from all your slips, including any T4",
                    &mut ca.tax_withheld_cents,
                    "CA$",
                );
                ui.add(
                    egui::Label::new(body_txt(
                        "Pension splitting with a spouse isn't included.",
                        12.2,
                        pal.text_dim,
                    ))
                    .wrap(),
                );
            }
        });
    }

    fn render_line_schedule(&mut self, ui: &mut egui::Ui, pal: &Palette, res: &TaxReturnResult) {
        let list_w = ui.available_width();
        let phone = list_w < 480.0;
        for line in &res.lines {
            let selected = self.selected_line_id.as_deref() == Some(line.id.as_str());
            let resp = egui::Frame::new()
                .fill(if selected { pal.accent_bg } else { pal.bg_well })
                .stroke(Stroke::new(
                    if selected { 1.2_f32 } else { 0.8_f32 },
                    if selected {
                        pal.accent
                    } else {
                        pal.border_subtle
                    },
                ))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    let inner_w = (list_w - 26.0).max(200.0);
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);
                    if phone {
                        let color = if selected {
                            pal.accent
                        } else {
                            pal.text_primary
                        };
                        ui.horizontal_wrapped(|ui| {
                            pill(ui, &line.form, pal.accent, pal.accent_bg);
                            ui.label(mono_txt(&line.line_ref, 11.5, pal.text_dim));
                        });
                        let name = |ui: &mut egui::Ui| {
                            ui.label(body_txt(&line.label, 12.8, pal.text_primary));
                        };
                        split_row(ui, 118.0, name, |ui| {
                            ui.label(mono_txt(line.amount.format(), 13.5, color));
                        });
                        return;
                    }
                    // Right-align amount first so it can NEVER be pushed off the right edge!
                    // A fixed row height stops a row from stretching to fill the page.
                    let row = Vec2::new(inner_w, 22.0);
                    ui.allocate_ui_with_layout(
                        row,
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.label(mono_txt(
                                line.amount.format(),
                                13.5,
                                if selected {
                                    pal.accent
                                } else {
                                    pal.text_primary
                                },
                            ));
                            ui.add_space(10.0);
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    pill(ui, &line.form, pal.accent, pal.accent_bg);
                                    ui.label(mono_txt(&line.line_ref, 11.5, pal.text_dim));
                                    ui.add(
                                        egui::Label::new(body_txt(
                                            &line.label,
                                            12.8,
                                            pal.text_primary,
                                        ))
                                        .wrap(),
                                    );
                                },
                            );
                        },
                    );
                })
                .response
                .interact(egui::Sense::click());
            if resp.clicked() {
                self.selected_line_id = Some(line.id.clone());
            }
            ui.add_space(4.0);
        }

        ui.add_space(10.0);
        if let Some(line) = self
            .selected_line_id
            .as_deref()
            .and_then(|id| res.find_line(id))
            .or_else(|| res.lines.last())
        {
            egui::Frame::new()
                .fill(pal.bg_well)
                .stroke(Stroke::new(1.2_f32, pal.accent.gamma_multiply(0.6)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    let inner_w = (list_w - 30.0).max(200.0);
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);
                    pill(ui, "SEE THE MATH", pal.accent, pal.accent_bg);
                    let name = format!("{} {} — {}", line.form, line.line_ref, line.label);
                    let title = |ui: &mut egui::Ui| {
                        ui.label(semi(name, 13.0, pal.text_primary));
                    };
                    split_row(ui, 124.0, title, |ui| {
                        ui.label(mono_txt(line.amount.format(), 14.5, pal.accent));
                    });
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(mono_txt(&line.formula, 12.0, pal.text_primary)).wrap(),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        pill(ui, &line.citation, pal.sky_blue, pal.sky_blue_bg);
                        for inp in &line.inputs {
                            pill(ui, inp, pal.text_secondary, pal.bg_card);
                        }
                    });
                });
        }
    }
}

impl eframe::App for TaxCraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.egui_ctx = ctx.clone();
        }
        if self.applied_theme != Some(self.theme) {
            apply_theme_style(ctx, self.theme);
            self.applied_theme = Some(self.theme);
            // Phones show the page itself behind their bottom bar, so it follows the app's colours.
            #[cfg(target_arch = "wasm32")]
            if let Some(page) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.document_element())
            {
                let [r, g, b, _] = Palette::for_mode(self.theme).bg_card.to_array();
                let _ = page.set_attribute("style", &format!("background:rgb({r},{g},{b})"));
            }
        }
        if !self.zoom_applied {
            #[cfg(not(target_arch = "wasm32"))]
            ctx.set_zoom_factor(1.30);
            self.zoom_applied = true;
        }
        let pal = Palette::for_mode(self.theme);

        self.drain_bg_events(ctx);

        // Global Drag-and-Drop (Native paths + WebAssembly in-memory bytes)
        #[cfg(not(target_arch = "wasm32"))]
        {
            let dropped: Vec<PathBuf> = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect()
            });
            for p in dropped {
                self.ingest_local_path(ctx, p);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let dropped: Vec<(String, Vec<u8>)> = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.bytes.as_ref().map(|b| (f.name.clone(), b.to_vec())))
                    .collect()
            });
            for (name, bytes) in dropped {
                self.ingest_local_bytes(name, bytes);
            }
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());

        let us_res = calculate_us_2026(&self.us);
        let ca_res = calculate_ca_2026(&self.ca);
        let cb_res = calculate_cross_border_2026(&self.cb);
        let biz_res = calculate_business_2026(&self.biz);

        let (active_taxpayer, active_result, active_biz_exp): (String, &TaxReturnResult, Money) =
            if self.scope == FilingScope::Business {
                let bcur = if self.biz.entity == BusinessEntityType::CaCorpT2 {
                    Currency::CAD
                } else {
                    Currency::USD
                };
                (
                    self.biz.company_name.clone(),
                    &biz_res,
                    self.biz.expenses.total(bcur),
                )
            } else {
                match self.country {
                    CountryMode::Us2026 => (
                        self.us.taxpayer_name.clone(),
                        &us_res,
                        self.us.expenses.total(Currency::USD),
                    ),
                    CountryMode::Ca2026 => (
                        self.ca.taxpayer_name.clone(),
                        &ca_res,
                        self.ca.expenses.total(Currency::CAD),
                    ),
                    CountryMode::CrossBorder => (
                        self.cb.taxpayer_name.clone(),
                        &cb_res.ca_return,
                        self.cb
                            .fx
                            .convert(self.cb.expenses_usd.total(Currency::USD), Currency::CAD),
                    ),
                }
            };

        let intel_report = if self.scope == FilingScope::Business {
            analyze_business_return(&self.biz, &biz_res)
        } else {
            match self.country {
                CountryMode::Us2026 => analyze_us_return(&self.us, &us_res),
                CountryMode::Ca2026 => analyze_ca_return(&self.ca, &ca_res),
                CountryMode::CrossBorder => analyze_ca_return(&self.ca, &cb_res.ca_return),
            }
        };

        // 1. RESPONSIVE TOP BAR (adapts smoothly when shrunk narrow)
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_card)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .inner_margin(Margin::symmetric(14, 9)),
            )
            .show(ctx, |ui| {
                let icon_id = self
                    .icon_tex
                    .get_or_insert_with(|| load_app_icon_texture(ctx))
                    .id();
                let compact = ui.available_width() < 760.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                    ui.add(egui::Image::new((icon_id, Vec2::new(34.0, 34.0))));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("TaxCraft")
                                    .font(FontId::new(18.0, bold_family()))
                                    .color(pal.text_primary),
                            );
                            pill(ui, "2026", pal.accent, pal.accent_bg);
                        });
                        if !compact {
                            ui.label(body_txt(
                                "Private, local-first tax intelligence",
                                10.8,
                                pal.text_dim,
                            ));
                        }
                    });

                    let (lbl, val, fg, bg) = if self.scope == FilingScope::Business {
                        (
                            "CORP TAX",
                            biz_res.total_tax.format(),
                            pal.accent,
                            pal.accent_bg,
                        )
                    } else if self.country == CountryMode::CrossBorder {
                        (
                            "COMBINED",
                            cb_res.combined_net_tax_cad.format(),
                            pal.accent,
                            pal.accent_bg,
                        )
                    } else if active_result.gross_income.cents == 0
                        && active_result.refund_or_owing.cents == 0
                    {
                        ("", String::new(), pal.text_secondary, pal.bg_well)
                    } else if active_result.refund_or_owing.cents >= 0 {
                        (
                            "REFUND",
                            active_result.refund_or_owing.format(),
                            pal.emerald,
                            pal.emerald_bg,
                        )
                    } else {
                        (
                            "OWING",
                            active_result.refund_or_owing.format(),
                            pal.coral,
                            pal.coral_bg,
                        )
                    };

                    if compact {
                        // Row one ends with the amount. The buttons get a row of their own, below.
                        if !lbl.is_empty() {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    egui::Frame::new()
                                        .fill(bg)
                                        .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.5)))
                                        .corner_radius(CornerRadius::same(9))
                                        .inner_margin(Margin::symmetric(9, 4))
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            ui.label(semi(lbl, 9.5, fg));
                                            ui.label(mono_txt(&val, 13.5, fg));
                                        });
                                },
                            );
                        }
                    } else {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let theme_lbl = if self.theme == ThemeMode::Light {
                                "Dark"
                            } else {
                                "Light"
                            };
                            if ui.button(theme_lbl).clicked() {
                                self.theme = if self.theme == ThemeMode::Light {
                                    ThemeMode::Dark
                                } else {
                                    ThemeMode::Light
                                };
                            }
                            let ai_btn = egui::Button::new(semi(
                                if self.show_copilot {
                                    "Close Help"
                                } else {
                                    "Help"
                                },
                                12.5,
                                if self.show_copilot {
                                    pal.accent_fg
                                } else {
                                    pal.sky_blue
                                },
                            ))
                            .fill(if self.show_copilot {
                                pal.sky_blue
                            } else {
                                pal.sky_blue_bg
                            })
                            .stroke(Stroke::new(1.0_f32, pal.sky_blue.gamma_multiply(0.45)));
                            if ui.add(ai_btn).clicked() {
                                self.show_copilot = !self.show_copilot;
                            }
                            let sec_active = self.page == ActivePage::Security;
                            let sec_btn = egui::Button::new(semi(
                                if sec_active { "<- Taxes" } else { "Security" },
                                12.5,
                                if sec_active {
                                    pal.emerald_fg
                                } else {
                                    pal.emerald
                                },
                            ))
                            .fill(if sec_active {
                                pal.emerald
                            } else {
                                pal.emerald_bg
                            })
                            .stroke(Stroke::new(1.0_f32, pal.emerald.gamma_multiply(0.45)));
                            if ui.add(sec_btn).clicked() {
                                self.page = if sec_active {
                                    ActivePage::Wizard
                                } else {
                                    ActivePage::Security
                                };
                            }
                            let forms_active = self.page == ActivePage::Forms;
                            if ui
                                .button(if forms_active { "<- Guided" } else { "Forms" })
                                .clicked()
                            {
                                self.page = if forms_active {
                                    ActivePage::Wizard
                                } else {
                                    ActivePage::Forms
                                };
                            }
                            if !lbl.is_empty() {
                                egui::Frame::new()
                                    .fill(bg)
                                    .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.5)))
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(Margin::symmetric(11, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(semi(lbl, 10.5, fg));
                                            if !val.is_empty() {
                                                ui.label(mono_txt(&val, 14.8, fg));
                                            }
                                        });
                                    });
                            }
                        });
                    }
                });
                if compact {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let size = Vec2::new((ui.available_width() - 24.0) / 4.0, 32.0);
                        let tab = |ui: &mut egui::Ui,
                                   text: &str,
                                   on: bool,
                                   color: Color32,
                                   fill: Color32| {
                            let btn = egui::Button::new(semi(
                                text,
                                12.5,
                                if on { pal.bg_canvas } else { color },
                            ))
                            .fill(if on { color } else { fill })
                            .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.45)));
                            ui.add_sized(size, btn).clicked()
                        };
                        let forms = self.page == ActivePage::Forms;
                        if tab(
                            ui,
                            if forms { "<- Taxes" } else { "Forms" },
                            forms,
                            pal.text_primary,
                            pal.bg_well,
                        ) {
                            self.page = if forms {
                                ActivePage::Wizard
                            } else {
                                ActivePage::Forms
                            };
                        }
                        let security = self.page == ActivePage::Security;
                        if tab(
                            ui,
                            if security { "<- Taxes" } else { "Security" },
                            security,
                            pal.emerald,
                            pal.emerald_bg,
                        ) {
                            self.page = if security {
                                ActivePage::Wizard
                            } else {
                                ActivePage::Security
                            };
                        }
                        if tab(
                            ui,
                            if self.show_copilot { "Close" } else { "Help" },
                            self.show_copilot,
                            pal.sky_blue,
                            pal.sky_blue_bg,
                        ) {
                            self.show_copilot = !self.show_copilot;
                        }
                        let light = self.theme == ThemeMode::Light;
                        if tab(
                            ui,
                            if light { "Dark" } else { "Light" },
                            false,
                            pal.text_primary,
                            pal.bg_well,
                        ) {
                            self.theme = if light {
                                ThemeMode::Dark
                            } else {
                                ThemeMode::Light
                            };
                        }
                    });
                }
            });

        // 2. CONTEXTUAL STEP PROGRESS BAR (dynamically shows ONLY your steps)
        if self.page == ActivePage::Wizard {
            let steps = self.active_steps();
            let cur_idx = steps.iter().position(|&s| s == self.step).unwrap_or(0);
            egui::TopBottomPanel::top("progress_strip")
                .frame(
                    egui::Frame::new()
                        .fill(pal.bg_well)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .inner_margin(Margin::symmetric(16, 8)),
                )
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        // On a phone the full list would fill the screen, so it opens from one button
                        let narrow = ui.available_width() < 560.0;
                        if narrow {
                            let title = format!(
                                "Step {} of {}: {}",
                                cur_idx + 1,
                                steps.len(),
                                self.step.label()
                            );
                            ui.menu_button(semi(title, 12.5, pal.text_primary), |ui| {
                                for (i, s) in steps.iter().enumerate() {
                                    if ui
                                        .selectable_label(
                                            i == cur_idx,
                                            format!("{}. {}", i + 1, s.label()),
                                        )
                                        .clicked()
                                    {
                                        self.step = *s;
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                        for (i, s) in steps.iter().enumerate().filter(|_| !narrow) {
                            let active = i == cur_idx;
                            let done = i < cur_idx;
                            let fg = if active {
                                pal.accent_fg
                            } else if done {
                                pal.emerald
                            } else {
                                pal.text_dim
                            };
                            let fill = if active {
                                pal.accent
                            } else if done {
                                pal.emerald_bg
                            } else {
                                pal.bg_card
                            };
                            let txt = format!("{}. {}", i + 1, s.label());
                            let btn = egui::Button::new(semi(txt, 11.8, fg))
                                .fill(fill)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if active {
                                        pal.accent
                                    } else {
                                        pal.border_subtle
                                    },
                                ))
                                .corner_radius(CornerRadius::same(14));
                            if ui.add(btn).clicked() {
                                self.step = *s;
                            }
                        }
                        let gap_count = self.coverage_gaps(active_result).len();
                        if gap_count > 0 && self.step != WizardStep::ReviewAndFile {
                            let label = if gap_count == 1 {
                                "1 thing to check".to_string()
                            } else {
                                format!("{gap_count} things to check")
                            };
                            if ui.button(semi(label, 11.8, pal.text_primary)).clicked() {
                                self.step = WizardStep::ReviewAndFile;
                            }
                        }
                        if intel_report.total_potential_savings.cents > 0 {
                            pill(
                                ui,
                                &format!("+{} savings found", intel_report.total_potential_savings),
                                pal.emerald,
                                pal.emerald_bg,
                            );
                        }
                    });
                });
        }

        // 3. OPTIONAL RIGHT-SIDE AI HELP DRAWER
        if self.show_copilot {
            let screen = ctx.screen_rect().size();
            let frame = egui::Frame::new()
                .fill(pal.bg_card)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(Margin::same(14));
            let mut close = false;
            let body = |ui: &mut egui::Ui| {
                // Contents never get to widen the panel, so the return always stays visible.
                ui.set_max_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(semi("Help with your return", 15.5, pal.text_primary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("Close").clicked();
                    });
                });
                ui.add_space(6.0);

                new_tab_link(
                    ui,
                    "Get help on GitHub",
                    "https://github.com/islandmed/taxcraft-support",
                );
                ui.add_space(4.0);
                let quick_qs = quick_questions(&self.help_return());
                ui.horizontal_wrapped(|ui| {
                    for q in quick_qs.iter().copied() {
                        if ui.button(q).clicked() {
                            self.ask_copilot(q.to_string(), active_result);
                        }
                    }
                });
                ui.separator();

                let chat_h = (ui.available_height() - 48.0).max(60.0);
                egui::ScrollArea::vertical()
                    .max_height(chat_h)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for msg in &self.chat {
                            let fill = if msg.is_user {
                                pal.accent_bg
                            } else {
                                pal.bg_well
                            };
                            let stroke = if msg.is_user {
                                pal.accent.gamma_multiply(0.45)
                            } else {
                                pal.border_subtle
                            };
                            egui::Frame::new()
                                .fill(fill)
                                .stroke(Stroke::new(1.0_f32, stroke))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(semi(
                                        if msg.is_user { "You" } else { "TaxCraft" },
                                        11.0,
                                        if msg.is_user {
                                            pal.accent
                                        } else {
                                            pal.sky_blue
                                        },
                                    ));
                                    ui.label(body_txt(&msg.text, 12.8, pal.text_primary));
                                });
                            ui.add_space(6.0);
                        }
                    });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 96.0).max(100.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.chat_draft)
                            .hint_text("Ask a tax question...")
                            .margin(Margin::symmetric(10, 7))
                            .desired_width(w)
                            .vertical_align(egui::Align::Center),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("Ask").clicked() || enter {
                        let q = std::mem::take(&mut self.chat_draft);
                        self.ask_copilot(q, active_result);
                    }
                });
            };
            if screen.x >= 760.0 {
                egui::SidePanel::right("ai_copilot_drawer")
                    .exact_width((screen.x * 0.3).clamp(300.0, 360.0))
                    .resizable(false)
                    .frame(frame)
                    .show(ctx, body);
            } else {
                egui::TopBottomPanel::bottom("ai_copilot_sheet")
                    .exact_height((screen.y * 0.45).clamp(200.0, 420.0))
                    .resizable(false)
                    .frame(frame)
                    .show(ctx, body);
            }
            if close {
                self.show_copilot = false;
            }
        }

        // 4. BOTTOM CLICK-THROUGH NAVIGATION BAR
        egui::TopBottomPanel::bottom("wizard_nav")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_card)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .inner_margin(Margin::symmetric(18, 10)),
            )
            .show(ctx, |ui| {
                let narrow = ui.available_width() < 560.0;
                let toast = self.toast.as_ref().map(|(msg, kind)| {
                    let col = match kind {
                        ToastKind::Neutral => pal.text_dim,
                        ToastKind::Success => pal.emerald,
                        ToastKind::Error => pal.coral,
                    };
                    body_txt(msg, 12.2, col)
                });
                if let Some(t) = toast.clone().filter(|_| narrow) {
                    ui.add(egui::Label::new(t).truncate());
                }
                ui.horizontal(|ui| {
                    if self.page == ActivePage::Wizard {
                        if let Some(prev) = self.prev_step() {
                            if ui
                                .add(
                                    egui::Button::new(semi(
                                        if narrow {
                                            "<- Back".to_string()
                                        } else {
                                            format!("<- {}", prev.label())
                                        },
                                        13.0,
                                        pal.text_primary,
                                    ))
                                    .min_size(Vec2::new(if narrow { 84.0 } else { 132.0 }, 38.0)),
                                )
                                .clicked()
                            {
                                self.step = prev;
                            }
                        }
                    } else if ui
                        .add_sized(
                            [155.0, 36.0],
                            egui::Button::new(semi("<- Back to My Taxes", 13.0, pal.text_primary)),
                        )
                        .clicked()
                    {
                        self.page = ActivePage::Wizard;
                    }

                    if let Some(t) = toast.filter(|_| !narrow) {
                        ui.label(t);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.page == ActivePage::Wizard {
                            if let Some(next) = self.next_step() {
                                let btn = egui::Button::new(semi(
                                    format!(
                                        "{}: {} ->",
                                        if narrow { "Next" } else { "Continue" },
                                        next.label()
                                    ),
                                    13.8,
                                    pal.accent_fg,
                                ))
                                .fill(pal.accent)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(9))
                                .min_size(Vec2::new(if narrow { 185.0 } else { 215.0 }, 38.0));
                                if ui.add(btn).clicked() {
                                    self.step = next;
                                }
                            } else {
                                let btn = egui::Button::new(semi(
                                    "Export Free PDF",
                                    13.8,
                                    pal.emerald_fg,
                                ))
                                .fill(pal.emerald)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(9));
                                if ui.add_sized([200.0, 38.0], btn).clicked() {
                                    self.export_free_pdf(&active_taxpayer, active_result);
                                }
                            }
                        } else if ui.button("Export Free PDF").clicked() {
                            self.export_free_pdf(&active_taxpayer, active_result);
                        }
                    });
                });
            });

        // 5. MAIN CENTERED CONTEXTUAL WIZARD (or Forms Mode)
        let side_margin = if ctx.screen_rect().width() < 600.0 {
            12
        } else {
            24
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg_canvas).inner_margin(Margin::symmetric(side_margin, 16)))
            .show(ctx, |ui| {
                // Each page and step keeps its own scroll position, so a new step opens at the top.
                let scroll_id = (self.page as u8, self.step as u8);
                egui::ScrollArea::vertical().id_salt(scroll_id).show(ui, |ui| {
                    if self.page == ActivePage::Security {
                        let usable_w = (ui.available_width() - if ui.available_width() < 560.0 { 8.0 } else { 18.0 }).max(260.0);
                        let max_w = usable_w.min(860.0);
                        let pad = ((usable_w - max_w) * 0.5).max(0.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if pad > 0.0 {
                                ui.add_space(pad);
                            }
                            ui.vertical(|ui| {
                                // Buttons and tiles inside keep a gap; only the centring row above has none
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.set_min_width(max_w);
                                ui.set_max_width(max_w);

                                pill(ui, "SECURITY & PRIVACY ARCHITECTURE", pal.emerald, pal.emerald_bg);
                                ui.add_space(6.0);
                                ui.label(h1("Why TaxCraft Is Fundamentally Different", &pal));
                                ui.label(body_txt(
                                    "Big tax companies treat your financial life as a cloud subscription and ad funnel. TaxCraft is built in pure memory-safe Rust to stay 100% on your hardware and $0 forever.",
                                    14.5,
                                    pal.text_secondary,
                                ));
                                ui.add_space(14.0);

                                // Side-by-side comparison card
                                wizard_card(ui, &pal, |ui| {
                                    ui.label(h2("TaxCraft vs. Traditional Cloud Tax Software", &pal));
                                    ui.add_space(10.0);
                                    let rows = [
                                        (
                                            "Where your SSN / SIN & income live",
                                            if IS_WEB { "100% in your browser tab (WASM — zero uploads)" } else { "100% on your computer (offline)" },
                                            "Uploaded to corporate cloud databases",
                                        ),
                                        ("Accounts, ads & tracking pixels", if IS_WEB { "None. Visits are counted anonymously." } else { "Zero accounts, zero ads" }, "Tracked across upsell funnels & ad networks"),
                                        ("Pricing & form paywalls", "100% free, every feature", "$89-$250+ surprise upgrades + $64/state"),
                                        (
                                            "Slip & receipt scanning",
                                            if IS_WEB { "In-browser local parser (zero server upload)" } else { "Local offline Tesseract + pdftotext" },
                                            "Documents uploaded to cloud servers",
                                        ),
                                        ("How tax numbers are computed", "Auditable integer cents + IRS/CRA formula proof", "Closed black-box calculations"),
                                        ("Personal, Corp, Stocks & Cross-Border", "All built into one fast pure-Rust app", "Split into separate expensive editions"),
                                    ];
                                    // Responsive comparison rows (3 cols when wide, stacked when narrow)
                                    let wide_table = ui.available_width() >= 560.0;
                                    for (idx, (topic, ours, theirs)) in rows.iter().enumerate() {
                                        let bg = if idx % 2 == 0 { pal.bg_well } else { Color32::TRANSPARENT };
                                        egui::Frame::new()
                                            .fill(bg)
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::symmetric(10, 8))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                if wide_table {
                                                    text_columns(ui, 3, |cols| {
                                                        cols[0].add(egui::Label::new(semi(*topic, 12.8, pal.text_primary)).wrap());
                                                        cols[1].add(egui::Label::new(semi(*ours, 12.5, pal.emerald)).wrap());
                                                        cols[2].add(egui::Label::new(body_txt(*theirs, 12.2, pal.coral)).wrap());
                                                    });
                                                } else {
                                                    ui.add(egui::Label::new(semi(*topic, 13.0, pal.text_primary)).wrap());
                                                    ui.add(egui::Label::new(semi(format!("TaxCraft: {ours}"), 12.2, pal.emerald)).wrap());
                                                    ui.add(egui::Label::new(body_txt(format!("Cloud Tax: {theirs}"), 12.0, pal.coral)).wrap());
                                                }
                                            });
                                    }
                                });

                                // Technical Security Pillars
                                wizard_card(ui, &pal, |ui| {
                                    ui.label(h2("Built-In Security", &pal));
                                    ui.add_space(10.0);
                                    let cards = [
                                        (
                                            ("MEMORY SAFETY", pal.sky_blue, pal.sky_blue_bg),
                                            "Pure Rust + #![forbid(unsafe_code)]",
                                            "Every crate in the workspace forbids unsafe memory code at compile time, eliminating buffer overflows and memory corruption bugs.",
                                        ),
                                        (
                                            ("ZERO-FLOAT MATH", pal.accent, pal.accent_bg),
                                            "Deterministic Fixed-Point Cents",
                                            "All currency arithmetic uses integer minor units (i64 cents) with clickable formula provenance and IRS/CRA citations—never LLM math.",
                                        ),
                                        (
                                            (if IS_WEB { "ZERO-UPLOAD SANDBOX" } else { "HARDENED INTAKE" }, pal.emerald, pal.emerald_bg),
                                            if IS_WEB { "CSP-Locked WASM & Encrypted Vaults" } else { "Reads Slips Offline & Saves Locally" },
                                            if IS_WEB {
                                                "Enforces Content-Security-Policy (connect-src 'self') so your browser cannot transmit tax data to third parties, and seals saved returns with Argon2id + AES-256-GCM before download."
                                            } else {
                                                "Document intake enforces a 25 MiB cap, rejects symlinks, wipes OCR temp files immediately, and on Mac and Linux makes saved returns readable only by you."
                                            },
                                        ),
                                        (
                                            ("BRAND PROTECTION", pal.sky_blue, pal.sky_blue_bg),
                                            "Only trust taxcraft.app",
                                            "Use TaxCraft only at taxcraft.app. Get help at github.com/islandmed/taxcraft-support, and never post tax documents or ID numbers there.",
                                        ),
                                    ];
                                    if ui.available_width() >= 540.0 {
                                        for pair in cards.chunks(2) {
                                            text_columns(ui, 2, |cols| {
                                                for (ui, (badge, title, text)) in cols.iter_mut().zip(pair) {
                                                    info_card(ui, &pal, *badge, title, text);
                                                }
                                            });
                                        }
                                    } else {
                                        for (badge, title, text) in cards {
                                            info_card(ui, &pal, badge, title, text);
                                        }
                                    }
                                });
                            });
                        });
                        return;
                    }

                    if self.page == ActivePage::Forms {
                        ui.label(h1(format!("Forms & Audit Inspector — {}", active_result.jurisdiction), &pal));
                        ui.label(body_txt("Click any line below to inspect its exact formula and IRS/CRA citation.", 13.5, pal.text_secondary));
                        ui.add_space(10.0);
                        self.render_coverage(ui, &pal, active_result);
                        wizard_card(ui, &pal, |ui| {
                            draw_breakdown_bar(ui, &pal, active_result, active_biz_exp);
                        });
                        wizard_card(ui, &pal, |ui| {
                            self.render_line_schedule(ui, &pal, active_result);
                        });
                        return;
                    }

                    let usable_w = (ui.available_width() - if ui.available_width() < 560.0 { 8.0 } else { 18.0 }).max(260.0);
                    let max_w = usable_w.min(820.0);
                    let pad = ((usable_w - max_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if pad > 0.0 {
                            ui.add_space(pad);
                        }
                        ui.vertical(|ui| {
                            // Buttons and tiles inside keep a gap; only the centring row above has none
                            ui.spacing_mut().item_spacing.x = 10.0;
                            ui.set_min_width(max_w);
                            ui.set_max_width(max_w);

                            match self.step {
                                WizardStep::Welcome => {
                                                                        let narrow = ui.available_width() < 560.0;
                                    let title = h1("Let's do your 2026 taxes.", &pal);
                                    if narrow {
                                        ui.add(egui::Label::new(title.clone()).wrap());
                                    }
                                    let side = if narrow { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
                                    ui.horizontal(|ui| {
                                        if !narrow {
                                            ui.label(title);
                                        }
                                        ui.with_layout(side, |ui| {
                                            if ui.button("Load Demo Numbers").clicked() {
                                                self.us = UsReturnInput2026::default();
                                                self.ca = CaReturnInput2026::default();
                                                self.cb = CrossBorderInput2026::default();
                                                self.biz = BusinessReturnInput2026::default();
                                                self.life = LifeEvents {
                                                    has_job: true,
                                                    has_family: true,
                                                    has_personal_credits: true,
                                                    has_investments: true,
                                                    has_retirement: true,
                                                    has_self_employed: false,
                                                };
                                                self.toast = Some(("Loaded sample personal numbers (zero business clutter).".into(), ToastKind::Success));
                                            }
                                        });
                                    });
                                    ui.label(body_txt(
                                        if IS_WEB {
                                            "Answer two quick questions to start. Your numbers never leave your browser."
                                        } else {
                                            "Answer two quick questions to start. Your numbers never leave this computer."
                                        },
                                        14.5,
                                        pal.text_secondary,
                                    ));
                                    ui.add_space(4.0);
                                    egui::Frame::new()
                                        .fill(pal.accent_bg)
                                        .stroke(Stroke::new(1.0_f32, pal.accent))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(Margin::symmetric(14, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(semi("E-File is coming in 2027.", 15.0, pal.accent));
                                                ui.label(body_txt("For your 2026 return, the last step shows you how to send it in.", 13.5, pal.text_primary));
                                            });
                                        });
                                    ui.add_space(6.0);

                                    padded_card(ui, &pal, 14, 8.0, |ui| {
                                        ui.label(h2("1. Who are you filing for?", &pal));
                                        ui.add_space(6.0);
                                        let tile = |scope, badge, title, subtitle| Tile { selected: self.scope == scope, badge, title, subtitle };
                                        let picked = choice_tiles(ui, &pal, &[
                                            tile(FilingScope::Personal, "1040 / T1", "Personal", "Jobs, families, self-employed"),
                                            tile(FilingScope::Business, "1120 / T2", "Business (Corp)", "US or Canadian corporation"),
                                            tile(FilingScope::PersonalAndBusiness, "OWNER + CORP", "Both", "Your corporation and you"),
                                        ]);
                                        if let Some(i) = picked {
                                            self.scope = [FilingScope::Personal, FilingScope::Business, FilingScope::PersonalAndBusiness][i];
                                        }
                                    });

                                    padded_card(ui, &pal, 14, 8.0, |ui| {
                                        ui.label(h2("2. Where are you filing?", &pal));
                                        ui.add_space(6.0);
                                        let tile = |country, badge, title, subtitle| Tile { selected: self.country == country, badge, title, subtitle };
                                        let picked = choice_tiles(ui, &pal, &[
                                            tile(CountryMode::Us2026, "IRS + ALL 50 + DC", "United States", "Federal, 50 states and DC"),
                                            tile(CountryMode::Ca2026, "CRA + ALL 13", "Canada", "Federal, provinces, territories"),
                                            tile(CountryMode::CrossBorder, "DUAL FILING", "US <-> Canada", "Income in both countries"),
                                        ]);
                                        match picked {
                                            Some(0) => {
                                                self.country = CountryMode::Us2026;
                                                if self.biz.entity == BusinessEntityType::CaCorpT2 {
                                                    self.biz.entity = BusinessEntityType::UsCCorp1120;
                                                }
                                                self.selected_line_id = Some("1040.line_16".into());
                                            }
                                            Some(1) => {
                                                self.country = CountryMode::Ca2026;
                                                self.biz.entity = BusinessEntityType::CaCorpT2;
                                                self.selected_line_id = Some("t1.line_42000".into());
                                            }
                                            Some(_) => {
                                                self.country = CountryMode::CrossBorder;
                                                self.selected_line_id = Some("t1.line_43500".into());
                                            }
                                            None => {}
                                        }
                                    });
                                }

                                WizardStep::Profile => {
                                    if self.scope == FilingScope::Business {
                                        ui.label(h1("Tell us about your corporation", &pal));
                                        ui.label(body_txt("Pure corporate flow — no personal tax clutter.", 14.0, pal.text_secondary));
                                        ui.add_space(12.0);
                                        wizard_card(ui, &pal, |ui| {
                                            ui.label(semi("Legal Company Name", 14.0, pal.text_primary));
                                            ui.add_space(4.0);
                                            styled_text_input(ui, &mut self.biz.company_name, "e.g. Acme Studio Inc.", 380.0);
                                            ui.add_space(12.0);
                                            ui.label(semi("Corporate Structure:", 14.0, pal.text_primary));
                                            ui.add_space(6.0);
                                            if self.country == CountryMode::Ca2026 {
                                                self.biz.entity = BusinessEntityType::CaCorpT2;
                                                pill(ui, "Canada CCPC (Form T2 — Small Business Deduction)", pal.accent, pal.accent_bg);
                                                ui.add_space(10.0);
                                                ui.label(semi("Primary Province of Incorporation:", 14.0, pal.text_primary));
                                                ui.horizontal_wrapped(|ui| {
                                                    for p in CaProvince::ALL {
                                                        let active = self.biz.ca_province == p;
                                                        let b = egui::Button::new(semi(format!("{} ({})", p.name(), p.code()), 12.0, if active { pal.accent_fg } else { pal.text_secondary }))
                                                            .fill(if active { pal.accent } else { pal.bg_well });
                                                        if ui.add(b).clicked() {
                                                            self.biz.ca_province = p;
                                                        }
                                                    }
                                                });
                                                ui.add_space(10.0);
                                                let sched5_open = self.show_biz_sched5 || !self.biz.ca_schedule5_allocations.is_empty();
                                                if ui.button(if sched5_open {
                                                    "Hide Multi-Province Corporate Allocation (T2 Schedule 5)"
                                                } else {
                                                    "+ Permanent establishments in multiple provinces? (T2 Schedule 5)"
                                                }).clicked() {
                                                    self.show_biz_sched5 = !sched5_open;
                                                }
                                                if self.show_biz_sched5 || !self.biz.ca_schedule5_allocations.is_empty() {
                                                    ui.add_space(6.0);
                                                    egui::Frame::new()
                                                        .fill(pal.bg_well)
                                                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                                        .corner_radius(CornerRadius::same(10))
                                                        .inner_margin(Margin::same(12))
                                                        .show(ui, |ui| {
                                                            ui.set_width(ui.available_width());
                                                            ui.add(egui::Label::new(body_txt("CRA T2 Schedule 5 splits corporate taxable income across provinces by revenue & payroll %. Any remaining % automatically stays in your primary province.", 12.0, pal.text_secondary)).wrap());
                                                            ui.add_space(6.0);
                                                            let mut rm_idx = None;
                                                            for (idx, alloc) in self.biz.ca_schedule5_allocations.iter_mut().enumerate() {
                                                                ui.horizontal_wrapped(|ui| {
                                                                    egui::ComboBox::from_id_salt(format!("biz_s5_prov_{idx}"))
                                                                        .selected_text(format!("{} ({})", alloc.province.name(), alloc.province.code()))
                                                                        .show_ui(ui, |ui| {
                                                                            for p in CaProvince::ALL {
                                                                                ui.selectable_value(&mut alloc.province, p, format!("{} ({})", p.name(), p.code()));
                                                                            }
                                                                        });
                                                                    let mut pct = alloc.share_bps as f64 / 100.0;
                                                                    if ui.add_sized([92.0, 28.0], egui::DragValue::new(&mut pct).speed(1.0).range(0.0..=100.0).suffix("%").fixed_decimals(1)).changed() {
                                                                        alloc.share_bps = (pct * 100.0).round() as i64;
                                                                    }
                                                                    if ui.button("Remove").clicked() {
                                                                        rm_idx = Some(idx);
                                                                    }
                                                                });
                                                            }
                                                            if let Some(i) = rm_idx {
                                                                self.biz.ca_schedule5_allocations.remove(i);
                                                            }
                                                            ui.add_space(4.0);
                                                            if ui.button("+ Add Province Split").clicked() {
                                                                let default_p = if self.biz.ca_province == CaProvince::ON { CaProvince::BC } else { CaProvince::ON };
                                                                self.biz.ca_schedule5_allocations.push(CaProvinceAllocation {
                                                                    province: default_p,
                                                                    share_bps: 2_500,
                                                                });
                                                            }
                                                        });
                                                }
                                            } else {
                                                let tile = |entity, badge, title, subtitle| Tile { selected: self.biz.entity == entity, badge, title, subtitle };
                                                let picked = choice_tiles(ui, &pal, &[
                                                    tile(BusinessEntityType::UsCCorp1120, "FORM 1120", "US C-Corporation", "21% flat federal corporate rate"),
                                                    tile(BusinessEntityType::UsSCorp1120S, "FORM 1120-S", "US S-Corporation", "Pass-through K-1; saves SE tax above salary"),
                                                ]);
                                                if let Some(i) = picked {
                                                    self.biz.entity = [BusinessEntityType::UsCCorp1120, BusinessEntityType::UsSCorp1120S][i];
                                                }
                                            }
                                        });
                                    } else {
                                        ui.label(h1("Tell us about you", &pal));
                                        ui.label(body_txt("Only check what actually happened in 2026—we'll hide everything else.", 14.0, pal.text_secondary));
                                        ui.add_space(12.0);

                                        wizard_card(ui, &pal, |ui| match self.country {
                                            CountryMode::Us2026 => {
                                                ui.label(semi("Full Name", 14.0, pal.text_primary));
                                                ui.add_space(4.0);
                                                styled_text_input(ui, &mut self.us.taxpayer_name, "Your full legal name", 380.0);
                                                ui.add_space(12.0);
                                                ui.label(semi("Filing Status", 14.0, pal.text_primary));
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    for (st, lbl) in [
                                                        (UsFilingStatus::Single, "Single"),
                                                        (UsFilingStatus::MarriedFilingJointly, "Married Filing Jointly"),
                                                        (UsFilingStatus::HeadOfHousehold, "Head of Household"),
                                                        (UsFilingStatus::MarriedFilingSeparately, "Married Filing Separately"),
                                                        (UsFilingStatus::QualifyingSurvivingSpouse, "Surviving Spouse with a Child"),
                                                    ] {
                                                        let active = self.us.filing_status == st;
                                                        let b = egui::Button::new(semi(lbl, 12.8, if active { pal.accent_fg } else { pal.text_primary }))
                                                            .fill(if active { pal.accent } else { pal.bg_well });
                                                        if ui.add(b).clicked() {
                                                            self.us.filing_status = st;
                                                        }
                                                    }
                                                });
                                                ui.add_space(12.0);
                                                ui.label(semi("Home State of Residence (All 50 States + DC included at $0)", 14.0, pal.text_primary));
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    let cur_name = state_name_for_code(&self.us.state_code);
                                                    egui::ComboBox::from_id_salt("us_home_state_combo")
                                                        .width(230.0)
                                                        .selected_text(format!("{} ({})", cur_name, self.us.state_code))
                                                        .show_ui(ui, |ui| {
                                                            for (code, label) in SUPPORTED_US_STATES {
                                                                if ui.selectable_label(self.us.state_code.eq_ignore_ascii_case(code), format!("{code} — {label}")).clicked() {
                                                                    self.us.state_code = (*code).to_string();
                                                                }
                                                            }
                                                        });
                                                    for quick in ["WA", "TX", "FL", "CA", "NY", "NJ", "IL", "VA"] {
                                                        let active = self.us.state_code.eq_ignore_ascii_case(quick);
                                                        let b = egui::Button::new(semi(quick, 11.8, if active { pal.accent_fg } else { pal.text_secondary }))
                                                            .fill(if active { pal.accent } else { pal.bg_well });
                                                        if ui.add(b).clicked() {
                                                            self.us.state_code = quick.to_string();
                                                        }
                                                    }
                                                });

                                                ui.add_space(10.0);
                                                let ms_open = self.show_multi_state || !self.us.additional_states.is_empty();
                                                if ui.button(if ms_open {
                                                    "Hide Multi-State Options"
                                                } else {
                                                    "+ Lived, worked, or earned income in another state in 2026?"
                                                }).clicked() {
                                                    self.show_multi_state = !ms_open;
                                                }

                                                if self.show_multi_state || !self.us.additional_states.is_empty() {
                                                    ui.add_space(6.0);
                                                    egui::Frame::new()
                                                        .fill(pal.bg_well)
                                                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                                        .corner_radius(CornerRadius::same(10))
                                                        .inner_margin(Margin::same(12))
                                                        .show(ui, |ui| {
                                                            ui.set_width(ui.available_width());
                                                            ui.horizontal_wrapped(|ui| {
                                                                pill(ui, "MULTI-STATE AT $0", pal.emerald, pal.emerald_bg);
                                                                ui.add(egui::Label::new(body_txt("Automatic Resident Other-State Tax Credit (OSTC) prevents double state tax.", 12.0, pal.text_secondary)).wrap());
                                                            });
                                                            ui.add_space(6.0);
                                                            dollar_row(ui, &pal, &format!("{} (Home State) Tax Withheld", state_name_for_code(&self.us.state_code)), "W-2 Box 17 for your home state", &mut self.us.home_state_withheld_cents, "$");
                                                            ui.add_space(6.0);
                                                            ui.horizontal_wrapped(|ui| {
                                                                if ui.button("+ Add Part-Year State (Moved)").clicked() {
                                                                    let def = if self.us.state_code == "CA" { "WA" } else { "CA" };
                                                                    self.us.additional_states.push(AdditionalStateFiling {
                                                                        state_code: def.into(),
                                                                        residency: StateResidencyKind::PartYear,
                                                                        sourced_income_cents: 0,
                                                                        state_withheld_cents: 0,
                                                                    });
                                                                }
                                                                if ui.button("+ Add Non-Resident State (Work / Rental)").clicked() {
                                                                    let def = if self.us.state_code == "NY" { "NJ" } else { "NY" };
                                                                    self.us.additional_states.push(AdditionalStateFiling {
                                                                        state_code: def.into(),
                                                                        residency: StateResidencyKind::NonResident,
                                                                        sourced_income_cents: 0,
                                                                        state_withheld_cents: 0,
                                                                    });
                                                                }
                                                            });
                                                            let mut rm_idx = None;
                                                            for (idx, st) in self.us.additional_states.iter_mut().enumerate() {
                                                                ui.add_space(6.0);
                                                                egui::Frame::new()
                                                                    .fill(pal.bg_card)
                                                                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                                                    .corner_radius(CornerRadius::same(8))
                                                                    .inner_margin(Margin::same(10))
                                                                    .show(ui, |ui| {
                                                                        ui.set_width(ui.available_width());
                                                                        ui.horizontal_wrapped(|ui| {
                                                                            egui::ComboBox::from_id_salt(format!("us_extra_st_{idx}"))
                                                                                .width(170.0)
                                                                                .selected_text(format!("{} ({})", state_name_for_code(&st.state_code), st.state_code))
                                                                                .show_ui(ui, |ui| {
                                                                                    for (code, label) in SUPPORTED_US_STATES {
                                                                                        if ui.selectable_label(st.state_code.eq_ignore_ascii_case(code), format!("{code} — {label}")).clicked() {
                                                                                            st.state_code = (*code).to_string();
                                                                                        }
                                                                                    }
                                                                                });
                                                                            if ui.selectable_label(st.residency == StateResidencyKind::PartYear, "Part-Year").clicked() {
                                                                                st.residency = StateResidencyKind::PartYear;
                                                                            }
                                                                            if ui.selectable_label(st.residency == StateResidencyKind::NonResident, "Non-Resident").clicked() {
                                                                                st.residency = StateResidencyKind::NonResident;
                                                                            }
                                                                            if ui.button("Remove").clicked() {
                                                                                rm_idx = Some(idx);
                                                                            }
                                                                        });
                                                                        ui.add_space(4.0);
                                                                        ui.horizontal_wrapped(|ui| {
                                                                            ui.label(body_txt("Income earned here:", 12.2, pal.text_secondary));
                                                                            let mut inc = st.sourced_income_cents as f64 / 100.0;
                                                                            if ui.add_sized([120.0, 28.0], egui::DragValue::new(&mut inc).speed(250.0).range(0.0..=5_000_000.0).prefix("$").fixed_decimals(0)).changed() {
                                                                                st.sourced_income_cents = (inc * 100.0).round() as i64;
                                                                            }
                                                                            ui.label(body_txt("Tax withheld:", 12.2, pal.text_secondary));
                                                                            let mut wh = st.state_withheld_cents as f64 / 100.0;
                                                                            if ui.add_sized([110.0, 28.0], egui::DragValue::new(&mut wh).speed(100.0).range(0.0..=1_000_000.0).prefix("$").fixed_decimals(0)).changed() {
                                                                                st.state_withheld_cents = (wh * 100.0).round() as i64;
                                                                            }
                                                                        });
                                                                    });
                                                            }
                                                            if let Some(i) = rm_idx {
                                                                self.us.additional_states.remove(i);
                                                            }
                                                        });
                                                }
                                            }
                                            CountryMode::Ca2026 => {
                                                ui.label(semi("Full Name", 14.0, pal.text_primary));
                                                ui.add_space(4.0);
                                                styled_text_input(ui, &mut self.ca.taxpayer_name, "Your full legal name", 380.0);
                                                ui.add_space(12.0);
                                                ui.label(semi("Province or Territory of Residence (Dec 31, 2026)", 14.0, pal.text_primary));
                                                ui.add(egui::Label::new(body_txt("CRA rule: even if you moved mid-year, personal tax is filed once using your Dec 31 province.", 12.0, pal.text_dim)).wrap());
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    for p in CaProvince::ALL {
                                                        let active = self.ca.province == p;
                                                        let b = egui::Button::new(semi(format!("{} ({})", p.name(), p.code()), 11.8, if active { pal.accent_fg } else { pal.text_secondary }))
                                                            .fill(if active { pal.accent } else { pal.bg_well });
                                                        if ui.add(b).clicked() {
                                                            self.ca.province = p;
                                                        }
                                                    }
                                                });

                                                ui.add_space(10.0);
                                                let mp_open = self.show_multi_prov
                                                    || self.ca.quebec_tax_transfer_cents > 0
                                                    || !self.ca.multi_prov_allocations.is_empty();
                                                if ui.button(if mp_open {
                                                    "Hide Multi-Province Options"
                                                } else {
                                                    "+ Worked in Quebec (RL-1) or multi-province business (Form T2203)?"
                                                }).clicked() {
                                                    self.show_multi_prov = !mp_open;
                                                }

                                                if self.show_multi_prov
                                                    || self.ca.quebec_tax_transfer_cents > 0
                                                    || !self.ca.multi_prov_allocations.is_empty()
                                                {
                                                    ui.add_space(6.0);
                                                    egui::Frame::new()
                                                        .fill(pal.bg_well)
                                                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                                        .corner_radius(CornerRadius::same(10))
                                                        .inner_margin(Margin::same(12))
                                                        .show(ui, |ui| {
                                                            ui.set_width(ui.available_width());
                                                            dollar_row(
                                                                ui,
                                                                &pal,
                                                                "Quebec / Cross-Province Tax Transfer (Line 43800)",
                                                                "RL-1 Quebec tax withheld transferred to CRA if you lived outside Quebec on Dec 31",
                                                                &mut self.ca.quebec_tax_transfer_cents,
                                                                "CA$",
                                                            );
                                                            ui.add_space(8.0);
                                                            ui.label(semi("Form T2203 — Multi-Province Business Allocation (Optional)", 13.0, pal.text_primary));
                                                            ui.add(egui::Label::new(body_txt("Only if you operated a sole proprietorship with permanent establishments in 2+ provinces. Any remaining % stays in your Dec 31 province.", 11.8, pal.text_dim)).wrap());
                                                            ui.add_space(4.0);
                                                            let mut rm_idx = None;
                                                            for (idx, alloc) in self.ca.multi_prov_allocations.iter_mut().enumerate() {
                                                                ui.horizontal_wrapped(|ui| {
                                                                    egui::ComboBox::from_id_salt(format!("ca_t2203_prov_{idx}"))
                                                                        .selected_text(format!("{} ({})", alloc.province.name(), alloc.province.code()))
                                                                        .show_ui(ui, |ui| {
                                                                            for p in CaProvince::ALL {
                                                                                ui.selectable_value(&mut alloc.province, p, format!("{} ({})", p.name(), p.code()));
                                                                            }
                                                                        });
                                                                    let mut pct = alloc.share_bps as f64 / 100.0;
                                                                    if ui.add_sized([92.0, 28.0], egui::DragValue::new(&mut pct).speed(1.0).range(0.0..=100.0).suffix("%").fixed_decimals(1)).changed() {
                                                                        alloc.share_bps = (pct * 100.0).round() as i64;
                                                                    }
                                                                    if ui.button("Remove").clicked() {
                                                                        rm_idx = Some(idx);
                                                                    }
                                                                });
                                                            }
                                                            if let Some(i) = rm_idx {
                                                                self.ca.multi_prov_allocations.remove(i);
                                                            }
                                                            ui.add_space(4.0);
                                                            if ui.button("+ Add Another Province (T2203)").clicked() {
                                                                let def_p = if self.ca.province == CaProvince::ON { CaProvince::QC } else { CaProvince::ON };
                                                                self.ca.multi_prov_allocations.push(CaProvinceAllocation {
                                                                    province: def_p,
                                                                    share_bps: 3_000,
                                                                });
                                                            }
                                                        });
                                                }
                                            }
                                            CountryMode::CrossBorder => {
                                                ui.label(semi("Full Name", 14.0, pal.text_primary));
                                                ui.add_space(4.0);
                                                styled_text_input(ui, &mut self.cb.taxpayer_name, "Your full legal name", 380.0);
                                                ui.add_space(10.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(semi("Exchange Rate (CAD per 1 USD):", 13.5, pal.text_primary));
                                                    let mut fx_v = self.cb.fx.cad_per_usd_micro as f64 / 1_000_000.0;
                                                    if ui.add_sized([92.0, 30.0], egui::DragValue::new(&mut fx_v).speed(0.005).range(1.0..=2.0).fixed_decimals(4)).changed() {
                                                        self.cb.fx.cad_per_usd_micro = (fx_v * 1_000_000.0).round() as i64;
                                                    }
                                                });
                                            }
                                        });

                                        if self.country != CountryMode::CrossBorder {
                                            wizard_card(ui, &pal, |ui| {
                                                ui.label(h2("What applies to your 2026 personal return?", &pal));
                                                ui.label(body_txt("Nothing is pre-checked. Click only what applies—each tile adds one focused step.", 12.5, pal.text_dim));
                                                ui.add_space(10.0);

                                                let us = self.country == CountryMode::Us2026;
                                                let tile = |selected, title, us_sub, ca_sub| Tile { selected, badge: "CLICK TO ADD", title, subtitle: if us { us_sub } else { ca_sub } };
                                                let rows = [
                                                    [
                                                        tile(self.life.has_job, "Job or Salary", "W-2 wages & tax withheld", "T4 employment income & tax deducted"),
                                                        tile(self.life.has_family, "Kids & Childcare", "Child Tax Credit ($2,200/child) & Childcare", "Childcare deduction (Form T778)"),
                                                    ],
                                                    [
                                                        tile(self.life.has_personal_credits, "Personal Credits & Deductions", "Charity, Medical, Student Loans, Mortgage & SALT", "Charity (up to 29%), Medical, Tuition & Student Loans"),
                                                        tile(self.life.has_investments, "Stocks, Dividends & Crypto", "1099-B wash-sale scanner, dividends & crypto", "T5008 ACB superficial-loss scanner, T5 & crypto"),
                                                    ],
                                                    [
                                                        tile(self.life.has_retirement, "Retirement Savings", "Traditional IRA or 401(k) contributions", "RRSP or FHSA deductions"),
                                                        Tile { badge: "OPTIONAL", ..tile(self.life.has_self_employed, "Unincorporated Side Business", "Optional: unincorporated 1099 / Schedule C only", "Optional: unincorporated T2125 freelance only") },
                                                    ],
                                                ];
                                                let mut picked = None;
                                                for (r, row) in rows.iter().enumerate() {
                                                    if let Some(i) = choice_tiles(ui, &pal, row) {
                                                        picked = Some(r * 2 + i);
                                                    }
                                                }
                                                let life = &mut self.life;
                                                if let Some(i) = picked {
                                                    let on = [
                                                        &mut life.has_job,
                                                        &mut life.has_family,
                                                        &mut life.has_personal_credits,
                                                        &mut life.has_investments,
                                                        &mut life.has_retirement,
                                                        &mut life.has_self_employed,
                                                    ];
                                                    let on = on.into_iter().nth(i).expect("six tiles");
                                                    *on = !*on;
                                                }
                                            });
                                            self.render_quick_questions(ui, &pal);
                                        }
                                    }
                                }

                                WizardStep::UploadDocs => {
                                    ui.label(h1("Have tax slips or receipts? Drop them here.", &pal));
                                    ui.label(body_txt(
                                        if IS_WEB {
                                            "TaxCraft reads the amounts from T4, W-2, RL-1, T5008 and RRSP PDFs, right in your browser. Your files are never uploaded."
                                        } else {
                                            "100% local offline OCR (`pdftotext` + `tesseract`). Drag & drop W-2, T4, RL-1, T5008, medical/charity receipts, or CSVs—nothing leaves your computer."
                                        },
                                        14.0,
                                        pal.text_secondary,
                                    ));
                                    ui.add_space(12.0);

                                    wizard_card(ui, &pal, |ui| {
                                        let drop_w = (ui.available_width() - 48.0).max(160.0);
                                        egui::Frame::new()
                                            .fill(pal.bg_well)
                                            .stroke(Stroke::new(1.5_f32, pal.accent.gamma_multiply(0.55)))
                                            .corner_radius(CornerRadius::same(12))
                                            .inner_margin(Margin::same(22))
                                            .show(ui, |ui| {
                                                ui.set_min_width(drop_w);
                                                ui.set_max_width(drop_w);
                                                ui.vertical_centered(|ui| {
                                                    pill(
                                                        ui,
                                                        if self.scanning_busy {
                                                            "SCANNING LOCALLY..."
                                                        } else if IS_WEB {
                                                            "YOUR FILES STAY ON THIS DEVICE"
                                                        } else {
                                                            "100% OFFLINE LOCAL OCR"
                                                        },
                                                        if self.scanning_busy { pal.accent } else { pal.emerald },
                                                        if self.scanning_busy { pal.accent_bg } else { pal.emerald_bg },
                                                    );
                                                    ui.add_space(8.0);
                                                    ui.add(egui::Label::new(semi(if IS_WEB { "Drop your PDF slips or brokerage CSVs here" } else { "Drop your PDFs, photos or CSVs here" }, 15.0, pal.text_primary)).wrap());
                                                    ui.add_space(10.0);
                                                    let up = egui::Button::new(semi("Choose Files from Computer...", 13.5, pal.accent_fg))
                                                        .fill(pal.accent)
                                                        .stroke(Stroke::NONE);
                                                    if ui.add_sized([drop_w.min(260.0), 38.0], up).clicked() {
                                                        self.pick_and_scan_files(ctx);
                                                    }
                                                });
                                            });

                                        ui.add_space(10.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(body_txt("Try a sample scan:", 12.0, pal.text_dim));
                                            if self.country == CountryMode::Us2026 {
                                                if ui.button("Sample US W-2").clicked() {
                                                    let sample = "Form W-2 Wage and Tax Statement 2026\nBox 1 Wages, tips, other compensation: $94,000.00\nBox 2 Federal income tax withheld: $16,200.00\nBox 12 Code D 401(k): $16,500.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("sample_w2_2026.pdf", "LOCAL PDF TEXT", sample, Currency::USD));
                                                }
                                                if ui.button("Sample Form 5498 (IRA)").clicked() {
                                                    let sample = "Fidelity Investments\nForm 5498 IRA Contribution Information 2026\nBox 1 IRA contributions: $7,500.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("fidelity_5498_2026.pdf", "LOCAL PDF TEXT", sample, Currency::USD));
                                                }
                                            } else {
                                                if ui.button("Sample Canada T4").clicked() {
                                                    let sample = "T4 Statement of Remuneration Paid 2026\n14 Employment income        22 Income tax deducted\n   98,500.00                   22,400.00\n20 RPP contributions        52 Pension adjustment\n   3,400.00                    6,800.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("sample_t4_2026.pdf", "LOCAL PDF TEXT", sample, Currency::CAD));
                                                }
                                                if ui.button("Sample RRSP Receipt").clicked() {
                                                    let sample = "Wealthsimple Investments Inc.\nOfficial RRSP Contribution Receipt 2026\nMarch 2 to December 31, 2026: $6,500.00\nFirst 60 days of 2027: $2,500.00\nTotal Contribution: $9,000.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("wealthsimple_rrsp_2026.pdf", "LOCAL PDF TEXT", sample, Currency::CAD));
                                                }
                                                if ui.button("Sample Quebec RL-1").clicked() {
                                                    let sample = "Relevé 1 (RL-1) Revenu Québec 2026\nBox A Employment income: $82,000.00\nBox E Quebec income tax withheld: $10,800.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("sample_rl1_2026.pdf", "LOCAL PDF TEXT", sample, Currency::CAD));
                                                }
                                            }
                                            if ui.button("Sample Medical Receipt").clicked() {
                                                let sample = "Pacific Dental Clinic - Medical Receipt\nPatient Paid: $1,850.00";
                                                self.docs_inbox.insert(0, parse_tax_text("dental_receipt.jpg", "LOCAL TESSERACT OCR", sample, self.active_currency()));
                                            }
                                            if ui.button("Sample Charity Receipt").clicked() {
                                                let sample = "Official Donation Receipt for Income Tax Purposes\nEligible Amount of Gift: $1,200.00";
                                                self.docs_inbox.insert(0, parse_tax_text("charity_donation.pdf", "LOCAL PDF TEXT", sample, self.active_currency()));
                                            }
                                        });
                                    });

                                    if !self.docs_inbox.is_empty() {
                                        let unapplied_count = self.docs_inbox.iter().filter(|d| !d.applied).count();
                                        let mut apply_all = false;
                                        wizard_card(ui, &pal, |ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(h2(format!("Scanned Slips & Receipts ({})", self.docs_inbox.len()), &pal));
                                                if unapplied_count > 1 {
                                                    let b = egui::Button::new(semi(format!("Apply All ({unapplied_count})"), 12.2, pal.emerald_fg))
                                                        .fill(pal.emerald)
                                                        .stroke(Stroke::NONE);
                                                    if ui.add(b).clicked() {
                                                        apply_all = true;
                                                    }
                                                }
                                            });
                                            ui.add(egui::Label::new(body_txt("Review or adjust any detected box below before clicking Apply to Return.", 12.2, pal.text_dim)).wrap());
                                            ui.add_space(10.0);

                                            let mut apply_idx = None;
                                            let mut remove_idx = None;
                                            let card_w = (ui.available_width() - 30.0).max(160.0);
                                            for (idx, doc) in self.docs_inbox.iter_mut().enumerate() {
                                                egui::Frame::new()
                                                    .fill(pal.bg_well)
                                                    .stroke(Stroke::new(
                                                        if doc.applied { 1.5_f32 } else { 1.0_f32 },
                                                        if doc.applied { pal.emerald } else { pal.border_strong },
                                                    ))
                                                    .corner_radius(CornerRadius::same(11))
                                                    .inner_margin(Margin::same(14))
                                                    .show(ui, |ui| {
                                                        ui.set_min_width(card_w);
                                                        ui.set_max_width(card_w);

                                                        // Clean Row 1: Badges (never collide with filename or buttons)
                                                        ui.horizontal_wrapped(|ui| {
                                                            pill(ui, doc.kind.label(), pal.accent, pal.accent_bg);
                                                            pill(ui, &doc.method, pal.text_secondary, pal.bg_card);
                                                            if doc.applied {
                                                                pill(ui, "APPLIED TO RETURN", pal.emerald, pal.emerald_bg);
                                                            }
                                                        });
                                                        ui.add_space(5.0);

                                                        // Clean Row 2: Wrapping Filename
                                                        ui.add(egui::Label::new(semi(&doc.filename, 14.2, pal.text_primary)).wrap());
                                                        ui.add_space(6.0);
                                                        ui.separator();
                                                        ui.add_space(4.0);

                                                        // Editable Detected Boxes
                                                        if doc.fields.is_empty() {
                                                            ui.add(egui::Label::new(body_txt("No standard box numbers were auto-detected from this scan. Click 'Inspect OCR Text' below or add the box values manually:", 12.2, pal.text_secondary)).wrap());
                                                            ui.add_space(4.0);
                                                            if ui.button("+ Add Employment Income & Tax Deducted").clicked() {
                                                                let cur = if self.country == CountryMode::Ca2026 { Currency::CAD } else { Currency::USD };
                                                                let (k1, l1, k2, l2) = if cur == Currency::CAD {
                                                                    ("t4.employment", "T4 Box 14 — Employment Income", "t4.tax_withheld", "T4 Box 22 — Income Tax Deducted")
                                                                } else {
                                                                    ("w2.wages", "W-2 Box 1 — Wages", "w2.withheld", "W-2 Box 2 — Federal Tax Withheld")
                                                                };
                                                                doc.fields.push(ExtractedField { key: k1.into(), label: l1.into(), amount_cents: 0, currency: cur });
                                                                doc.fields.push(ExtractedField { key: k2.into(), label: l2.into(), amount_cents: 0, currency: cur });
                                                            }
                                                        } else {
                                                            for f in &mut doc.fields {
                                                                dollar_row(ui, &pal, &f.label, "", &mut f.amount_cents, f.currency.symbol());
                                                            }
                                                            if doc.kind == DocKind::CaT4 && !doc.fields.iter().any(|f| f.key == "t4.tax_withheld") {
                                                                if ui.button("+ Add Missing T4 Box 22 (Tax Deducted)").clicked() {
                                                                    doc.fields.push(ExtractedField {
                                                                        key: "t4.tax_withheld".into(),
                                                                        label: "T4 Box 22 — Income Tax Deducted".into(),
                                                                        amount_cents: 0,
                                                                        currency: Currency::CAD,
                                                                    });
                                                                }
                                                            }
                                                        }

                                                        ui.add_space(8.0);
                                                        // Clean Row 3: Action Footer (wraps cleanly on any width)
                                                        ui.horizontal_wrapped(|ui| {
                                                            if !doc.applied {
                                                                let b = egui::Button::new(semi("Apply to Return", 12.5, pal.emerald_fg))
                                                                    .fill(pal.emerald)
                                                                    .stroke(Stroke::NONE);
                                                                if ui.add(b).clicked() {
                                                                    apply_idx = Some(idx);
                                                                }
                                                            }
                                                            let ocr_open = self.show_raw_ocr_idx == Some(idx);
                                                            if ui.button(if ocr_open { "Hide OCR Text" } else { "Inspect OCR Text" }).clicked() {
                                                                self.show_raw_ocr_idx = if ocr_open { None } else { Some(idx) };
                                                            }
                                                            if ui.button("Remove").clicked() {
                                                                remove_idx = Some(idx);
                                                            }
                                                        });

                                                        if self.show_raw_ocr_idx == Some(idx) {
                                                            ui.add_space(8.0);
                                                            egui::Frame::new()
                                                                .fill(pal.bg_card)
                                                                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                                                .corner_radius(CornerRadius::same(8))
                                                                .inner_margin(Margin::same(10))
                                                                .show(ui, |ui| {
                                                                    egui::ScrollArea::vertical()
                                                                        .id_salt(format!("ocr_raw_{idx}"))
                                                                        .max_height(150.0)
                                                                        .show(ui, |ui| {
                                                                            ui.add(egui::Label::new(mono_txt(&doc.raw_text_preview, 11.0, pal.text_dim)).wrap());
                                                                        });
                                                                });
                                                        }
                                                    });
                                                ui.add_space(8.0);
                                            }
                                            if apply_all {
                                                for i in 0..self.docs_inbox.len() {
                                                    if !self.docs_inbox[i].applied {
                                                        self.apply_extracted_doc(i);
                                                    }
                                                }
                                            } else if let Some(i) = apply_idx {
                                                self.apply_extracted_doc(i);
                                            }
                                            if let Some(i) = remove_idx {
                                                self.docs_inbox.remove(i);
                                                if self.show_raw_ocr_idx == Some(i) {
                                                    self.show_raw_ocr_idx = None;
                                                }
                                            }
                                        });
                                    }
                                }

                                WizardStep::BusinessCorp => {
                                    ui.label(h1(format!("{} Numbers", self.biz.entity.label()), &pal));
                                    ui.label(body_txt("Enter your corporate revenue, owner salary, and operating expenses.", 14.0, pal.text_secondary));
                                    ui.add_space(12.0);
                                    wizard_card(ui, &pal, |ui| {
                                        let sym = if self.biz.entity == BusinessEntityType::CaCorpT2 { "CA$" } else { "$" };
                                        dollar_row(ui, &pal, "Corporate Gross Revenue", "Total annual sales, retainers & contracts", &mut self.biz.gross_revenue_cents, sym);
                                        dollar_row(ui, &pal, "Owner Salary (W-2 / T4)", "Deductible by the corporation", &mut self.biz.owner_salary_cents, sym);
                                        if self.scope == FilingScope::PersonalAndBusiness {
                                            if ui.button("Sync Owner Salary -> Personal W-2 / T4").clicked() {
                                                self.life.has_job = true;
                                                match self.country {
                                                    CountryMode::Us2026 => self.us.wages_w2_cents = self.biz.owner_salary_cents,
                                                    CountryMode::Ca2026 => self.ca.employment_t4_cents = self.biz.owner_salary_cents,
                                                    CountryMode::CrossBorder => self.cb.ca_sourced_income_cad_cents = self.biz.owner_salary_cents,
                                                }
                                                self.toast = Some(("Synced owner salary straight into your personal return!".into(), ToastKind::Success));
                                            }
                                            ui.add_space(6.0);
                                        }
                                        ui.separator();
                                        dollar_row(ui, &pal, "Hardware & Equipment", "", &mut self.biz.expenses.hardware_equipment_cents, sym);
                                        dollar_row(ui, &pal, "Software, Cloud & Hosting", "", &mut self.biz.expenses.software_cloud_cents, sym);
                                        dollar_row(ui, &pal, "Contractors & Payroll Staff", "", &mut self.biz.expenses.contractors_cents, sym);
                                        dollar_row(ui, &pal, "Office, Studio & Fees", "", &mut self.biz.expenses.platform_fees_cents, sym);
                                        dollar_row(ui, &pal, "Corporate Tax Instalments Paid", "", &mut self.biz.corporate_tax_instalments_cents, sym);

                                        ui.separator();
                                        ui.horizontal_wrapped(|ui| {
                                            pill(ui, &biz_res.jurisdiction, pal.sky_blue, pal.sky_blue_bg);
                                            ui.label(semi(
                                                format!("Corp Taxable: {}  •  Corp Tax: {}", biz_res.taxable_income, biz_res.total_tax),
                                                13.5,
                                                pal.text_primary,
                                            ));
                                        });
                                    });
                                }

                                WizardStep::JobIncome => {
                                    ui.label(h1(
                                        match self.country {
                                            CountryMode::Us2026 => "Your Job & W-2 Income",
                                            CountryMode::Ca2026 => "Your Job & T4 Income",
                                            CountryMode::CrossBorder => "Your Cross-Border Income",
                                        },
                                        &pal,
                                    ));
                                    ui.label(body_txt("Copy the main boxes from your slip—your refund ticker updates live.", 14.0, pal.text_secondary));
                                    ui.add_space(12.0);
                                    wizard_card(ui, &pal, |ui| match self.country {
                                        CountryMode::Us2026 => {
                                            dollar_row(ui, &pal, "W-2 Wages, tips, other compensation", "Found in W-2 Box 1", &mut self.us.wages_w2_cents, "$");
                                            dollar_row(ui, &pal, "Federal Tax Already Withheld", "W-2 Box 2, plus any quarterly payments to the IRS", &mut self.us.federal_withheld_cents, "$");
                                            if !coverage::NO_WAGE_TAX_STATES.contains(&self.us.state_code.as_str()) {
                                                dollar_row(ui, &pal, "State Tax Already Withheld", "W-2 Box 17, plus any quarterly payments to your state", &mut self.us.home_state_withheld_cents, "$");
                                            }
                                            if self.us.wages_w2_cents > 200_000_00 {
                                                dollar_row(ui, &pal, "Medicare Tax Withheld", "W-2 Box 6. Employers take extra on pay over $200,000", &mut self.us.medicare_withheld_cents, "$");
                                            }
                                        }
                                        CountryMode::Ca2026 => {
                                            dollar_row(ui, &pal, "T4 Employment Income", "Found in T4 Box 14", &mut self.ca.employment_t4_cents, "CA$");
                                            dollar_row(ui, &pal, "Income Tax Already Deducted", "T4 Box 22 + CRA instalments", &mut self.ca.tax_withheld_cents, "CA$");
                                        }
                                        CountryMode::CrossBorder => {
                                            dollar_row(ui, &pal, "US Income (USD)", "Auto-converted to CAD for CRA & reported in USD for IRS", &mut self.cb.us_sourced_freelance_usd_cents, "US$");
                                            dollar_row(ui, &pal, "Canadian Local Income (CAD)", "T4 Box 14 or CAD income", &mut self.cb.ca_sourced_income_cad_cents, "CA$");
                                            dollar_row(ui, &pal, "CRA Tax Already Withheld (CAD)", "T4 Box 22 + instalments", &mut self.cb.ca_withheld_cad_cents, "CA$");
                                        }
                                    });
                                }

                                WizardStep::FamilyAndKids => {
                                    ui.label(h1("Family, Dependents & Childcare", &pal));
                                    ui.label(body_txt(
                                        if self.country == CountryMode::Us2026 {
                                            "TaxCraft works out your Child Tax Credit, Earned Income Credit and childcare credit."
                                        } else {
                                            "Claim eligible daycare, camp, and caregiver expenses on Form T778 (Line 21400) to directly reduce taxable income."
                                        },
                                        14.0,
                                        pal.text_secondary,
                                    ));
                                    ui.add_space(12.0);
                                    wizard_card(ui, &pal, |ui| {
                                        if self.country == CountryMode::Us2026 {
                                            let text = |ui: &mut egui::Ui| {
                                                ui.label(semi("Qualifying Children (under age 17)", 14.0, pal.text_primary));
                                                ui.label(body_txt("Up to $2,200 Child Tax Credit per child (Schedule 8812)", 12.0, pal.text_dim));
                                            };
                                            split_row(ui, 112.0, text, |ui| {
                                                if ui.button("+").clicked() && self.us.qualifying_children < 12 {
                                                    self.us.qualifying_children += 1;
                                                }
                                                ui.label(mono_txt(format!(" {} ", self.us.qualifying_children), 16.0, pal.accent));
                                                if ui.button("-").clicked() && self.us.qualifying_children > 0 {
                                                    self.us.qualifying_children -= 1;
                                                }
                                            });
                                            ui.add_space(10.0);
                                            dollar_row(ui, &pal, "Child & Dependent Care Expenses Paid", "For children under 13, so you could work. If married, you both need to have worked", &mut self.us.childcare_expenses_cents, "$");
                                        } else {
                                            dollar_row(ui, &pal, "Eligible Child Care Expenses Paid", "Daycare, nanny, nursery school, day camps (CRA Form T778 Line 21400)", &mut self.ca.childcare_expenses_cents, "CA$");
                                        }
                                    });
                                }

                                WizardStep::PersonalCredits => {
                                    ui.label(h1("Personal Deductions & Credits", &pal));
                                    ui.label(body_txt(
                                        if self.country == CountryMode::Us2026 {
                                            "Enter your personal expenses—TaxCraft automatically picks Schedule A or the 2026 Standard Deduction, whichever saves you MORE."
                                        } else {
                                            "Claim Canadian charitable donations (up to 29% federal credit), medical expenses, tuition, and student loan interest."
                                        },
                                        14.0,
                                        pal.text_secondary,
                                    ));
                                    ui.add_space(12.0);
                                    wizard_card(ui, &pal, |ui| {
                                        if self.country == CountryMode::Us2026 {
                                            dollar_row(ui, &pal, "Student Loan Interest Paid", "Up to $2,500. Less at higher incomes", &mut self.us.student_loan_interest_cents, "$");
                                            ui.separator();
                                            ui.label(semi("Schedule A Itemized Items (Auto-Compared vs. Standard Deduction)", 13.5, pal.text_secondary));
                                            ui.add_space(6.0);
                                            dollar_row(ui, &pal, "Charitable Donations", "Cash gifts to registered charities. Counts a little even if you don't itemize", &mut self.us.charity_donations_cents, "$");
                                            dollar_row(ui, &pal, "Mortgage Interest Paid", "Form 1098 Box 1. Only the share on your first $750,000 of debt", &mut self.us.mortgage_interest_cents, "$");
                                            dollar_row(ui, &pal, "State & Local Taxes + Property Tax (SALT)", "Capped at $40,400 (less above $505,000 income)", &mut self.us.state_local_tax_paid_cents, "$");
                                            dollar_row(ui, &pal, "Out-of-Pocket Medical Expenses", "Deductible portion above 7.5% of AGI", &mut self.us.medical_expenses_cents, "$");
                                        } else {
                                            dollar_row(ui, &pal, "Charitable Donations", "14% federal credit on first CA$200, 29% on everything above CA$200", &mut self.ca.charity_donations_cents, "CA$");
                                            dollar_row(ui, &pal, "Eligible Medical Expenses", "Prescriptions, dental, vision (above 3% net income / $2,834)", &mut self.ca.medical_expenses_cents, "CA$");
                                            dollar_row(ui, &pal, "Eligible Tuition Fees (T2202)", "14% federal tuition tax credit (Schedule 11)", &mut self.ca.tuition_fees_cents, "CA$");
                                            dollar_row(ui, &pal, "Government Student Loan Interest", "14% federal + provincial tax credit (Line 31900)", &mut self.ca.student_loan_interest_cents, "CA$");
                                        }
                                    });
                                }

                                WizardStep::Investments => {
                                    ui.label(h1("Investments, Dividends & Capital Gains", &pal));
                                    ui.label(body_txt("Upload a brokerage CSV for automatic FIFO/ACB & 30-day Wash-Sale / Superficial-Loss detection, or enter totals below.", 14.0, pal.text_secondary));
                                    ui.add_space(12.0);
                                    wizard_card(ui, &pal, |ui| {
                                        let is_us = self.country == CountryMode::Us2026;
                                        let sym = if is_us { "$" } else { "CA$" };
                                        ui.horizontal_wrapped(|ui| {
                                            let up = egui::Button::new(semi("+ Add Brokerage CSV (Stocks / Crypto)...", 13.0, pal.accent_fg))
                                                .fill(pal.accent)
                                                .stroke(Stroke::NONE);
                                            if ui.add(up).clicked() {
                                                self.pick_and_scan_files(ctx);
                                            }
                                            if ui.button("Demo: Load Sample Trades (incl. NVDA Wash Sale)").clicked() {
                                                self.load_sample_brokerage();
                                            }
                                            if !self.brokerage_csvs.is_empty() && ui.button("Clear Brokerages").clicked() {
                                                self.brokerage_csvs.clear();
                                                self.brokerage = None;
                                                self.brokerage_applied = false;
                                            }
                                        });

                                        if let Some(rep) = self.brokerage.clone() {
                                            ui.add_space(10.0);
                                            ui.horizontal_wrapped(|ui| {
                                                pill(ui, &format!("{} source(s)", rep.sources.len()), pal.accent, pal.accent_bg);
                                                pill(ui, &format!("{} trades", rep.trades_processed), pal.sky_blue, pal.sky_blue_bg);
                                                if rep.total_roc_reduction.cents > 0 {
                                                    pill(ui, &format!("ROC Adj: {}", rep.total_roc_reduction), pal.text_secondary, pal.bg_well);
                                                }
                                                if rep.wash_sale_count > 0 {
                                                    pill(ui, &format!("{} WASH/SUPERFICIAL ({})", rep.wash_sale_count, rep.total_disallowed_loss), pal.coral, pal.coral_bg);
                                                }
                                                pill(ui, &format!("Net Gain: {}", rep.total_net_gain), pal.emerald, pal.emerald_bg);
                                                if self.brokerage_applied {
                                                    pill(ui, "APPLIED", pal.emerald, pal.emerald_bg);
                                                } else {
                                                    let b = egui::Button::new(semi("Apply Net Gains", 12.5, pal.emerald_fg))
                                                        .fill(pal.emerald)
                                                        .stroke(Stroke::NONE);
                                                    if ui.add(b).clicked() {
                                                        self.apply_brokerage_to_return();
                                                    }
                                                }
                                            });
                                            ui.add_space(4.0);
                                            ui.add(egui::Label::new(body_txt(format!("Merged brokerages: {} (supports BUY, SELL, DRIP, RSU_VEST, ROC & per-trade FX)", rep.sources.join(" + ")), 11.8, pal.text_dim)).wrap());
                                            ui.add_space(6.0);
                                            for d in &rep.dispositions {
                                                egui::Frame::new()
                                                    .fill(pal.bg_well)
                                                    .stroke(Stroke::new(1.0_f32, if d.wash_or_superficial { pal.coral } else { pal.border_subtle }))
                                                    .corner_radius(CornerRadius::same(8))
                                                    .inner_margin(Margin::symmetric(10, 6))
                                                    .show(ui, |ui| {
                                                        ui.set_width(ui.available_width());
                                                        let trade = |ui: &mut egui::Ui| {
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.label(mono_txt(&d.symbol, 13.0, pal.text_primary));
                                                                ui.label(body_txt(format!("{} -> {}", d.acquired_date, d.sold_date), 11.8, pal.text_dim));
                                                                if d.wash_or_superficial {
                                                                    pill(ui, "DISALLOWED LOSS", pal.coral, pal.coral_bg);
                                                                }
                                                            });
                                                        };
                                                        split_row(ui, 112.0, trade, |ui| {
                                                            ui.label(mono_txt(d.net_gain_loss.format(), 13.0, pal.text_primary));
                                                        });
                                                        ui.label(body_txt(&d.note, 11.8, pal.text_secondary));
                                                    });
                                                ui.add_space(4.0);
                                            }
                                        }

                                        ui.separator();
                                        if is_us {
                                            dollar_row(ui, &pal, "Interest & Ordinary Dividends", "1099-INT / 1099-DIV", &mut self.us.interest_dividends_cents, sym);
                                            dollar_row(ui, &pal, "Qualified Dividends", "1099-DIV Box 1b. Already part of the amount above", &mut self.us.qualified_dividends_cents, sym);
                                            dollar_row(ui, &pal, "Net Long-Term Capital Gains", "Schedule D / Form 8949", &mut self.us.long_term_cap_gains_cents, sym);
                                            if self.us.long_term_cap_gains_cents == 0 {
                                                dollar_row(ui, &pal, "Net Capital Loss", "Up to $3,000 counts this year. The rest carries forward", &mut self.us.capital_loss_cents, sym);
                                            }
                                        } else {
                                            dollar_row(ui, &pal, "Interest & Foreign Dividends", "T5 box 13 and box 15", &mut self.ca.interest_dividends_cents, sym);
                                            dollar_row(ui, &pal, "Eligible Canadian Dividends", "T5 box 24 (not box 25)", &mut self.ca.eligible_dividends_cents, sym);
                                            dollar_row(ui, &pal, "Other Canadian Dividends", "T5 box 10 (not box 11)", &mut self.ca.other_dividends_cents, sym);
                                            dollar_row(ui, &pal, "Realized Capital Gains (100%)", "50% taxable inclusion calculated automatically", &mut self.ca.capital_gains_cents, sym);
                                        }
                                    });
                                }

                                WizardStep::Retirement => {
                                    ui.label(h1(
                                        if self.country == CountryMode::Us2026 {
                                            "Retirement Accounts & Pensions (401(k), IRA, HSA)"
                                        } else {
                                            "RRSPs, Spousal RRSP, FHSA, DPSP & Pensions"
                                        },
                                        &pal,
                                    ));
                                    ui.label(body_txt(
                                        if self.country == CountryMode::Us2026 {
                                            "Add every 401(k), IRA, Solo 401(k), and HSA across all jobs/brokerages—TaxCraft tracks shared 2026 IRS caps automatically."
                                        } else {
                                            "Add multiple RRSPs, Group RRSPs, Spousal RRSPs, FHSAs, DPSPs (T4 Box 52), and RPPs—TaxCraft enforces shared CRA caps & prevents DPSP double-counting."
                                        },
                                        14.0,
                                        pal.text_secondary,
                                    ));
                                    ui.add_space(12.0);

                                    // Direct Local OCR Scanner right inside Retirement & Pensions
                                    wizard_card(ui, &pal, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            pill(ui, if IS_WEB { "IN-BROWSER PARSER" } else { "LOCAL OCR" }, pal.emerald, pal.emerald_bg);
                                            ui.label(semi(
                                                if self.country == CountryMode::Us2026 {
                                                    "Scan Form 5498, 5498-SA (HSA), or IRA Receipts"
                                                } else {
                                                    "Scan RRSP, Spousal RRSP, Group RRSP, FHSA (T4FHSA) or DPSP Receipts"
                                                },
                                                14.0,
                                                pal.text_primary,
                                            ));
                                        });
                                        ui.add(egui::Label::new(body_txt("Drop your PDFs here—TaxCraft auto-detects Wealthsimple, Questrade, Sun Life, TD, RBC, Vanguard, Fidelity, plan type, and Mar-Dec + First 60 Days totals.", 12.2, pal.text_dim)).wrap());
                                        ui.add_space(8.0);
                                        ui.horizontal_wrapped(|ui| {
                                            let scan_btn = egui::Button::new(semi(
                                                if self.country == CountryMode::Us2026 {
                                                    "Upload / Scan IRA & HSA Receipts (PDF / Photo)..."
                                                } else {
                                                    "Upload / Scan RRSP & FHSA Receipts (PDF / Photo)..."
                                                },
                                                12.8,
                                                pal.accent_fg,
                                            ))
                                            .fill(pal.accent)
                                            .stroke(Stroke::NONE);
                                            if ui.add(scan_btn).clicked() {
                                                self.pick_and_scan_files(ctx);
                                            }
                                            if self.country == CountryMode::Us2026 {
                                                if ui.button("Demo: Scan Fidelity Form 5498 (IRA)").clicked() {
                                                    let sample = "Fidelity Investments\nForm 5498 IRA Contribution Information 2026\nBox 1 IRA contributions: $7,500.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("fidelity_5498_2026.pdf", "LOCAL PDF TEXT", sample, Currency::USD));
                                                }
                                                if ui.button("Demo: Scan Vanguard 5498-SA (HSA)").clicked() {
                                                    let sample = "Vanguard Health Savings Account\nForm 5498-SA\nBox 2 Total contributions made in 2026: $4,400.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("vanguard_5498sa_2026.pdf", "LOCAL PDF TEXT", sample, Currency::USD));
                                                }
                                            } else {
                                                if ui.button("Demo: Scan Wealthsimple RRSP").clicked() {
                                                    let sample = "Wealthsimple Investments Inc.\nOfficial RRSP Contribution Receipt 2026\nTotal Contribution: $9,000.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("wealthsimple_rrsp_2026.pdf", "LOCAL PDF TEXT", sample, Currency::CAD));
                                                }
                                                if ui.button("Demo: Scan Questrade T4FHSA").clicked() {
                                                    let sample = "Questrade Inc.\nT4FHSA First Home Savings Account\nBox 18 Contributions: $8,000.00";
                                                    self.docs_inbox.insert(0, parse_tax_text("questrade_t4fhsa_2026.pdf", "LOCAL PDF TEXT", sample, Currency::CAD));
                                                }
                                            }
                                        });

                                        // Show any unapplied scanned Retirement Receipts right here for 1-click Apply!
                                        let mut apply_ret_idx = None;
                                        let mut dismiss_ret_idx = None;
                                        let card_w = (ui.available_width() - 28.0).max(160.0);
                                        for (idx, doc) in self.docs_inbox.iter_mut().enumerate() {
                                            if doc.kind != DocKind::RetirementReceipt || doc.applied {
                                                continue;
                                            }
                                            ui.add_space(8.0);
                                            egui::Frame::new()
                                                .fill(pal.bg_well)
                                                .stroke(Stroke::new(1.2_f32, pal.emerald))
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::same(12))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(card_w);
                                                    ui.set_max_width(card_w);
                                                    ui.horizontal_wrapped(|ui| {
                                                        pill(ui, "SCANNED RECEIPT", pal.emerald, pal.emerald_bg);
                                                        if let Some(inst) = &doc.institution {
                                                            pill(ui, inst, pal.accent, pal.accent_bg);
                                                        }
                                                        pill(ui, &doc.method, pal.text_secondary, pal.bg_card);
                                                    });
                                                    ui.add_space(4.0);
                                                    ui.add(egui::Label::new(semi(&doc.filename, 13.5, pal.text_primary)).wrap());
                                                    for f in &mut doc.fields {
                                                        dollar_row(ui, &pal, &f.label, "", &mut f.amount_cents, f.currency.symbol());
                                                    }
                                                    ui.add_space(6.0);
                                                    ui.horizontal_wrapped(|ui| {
                                                        let ab = egui::Button::new(semi("Add to Retirement Ledger", 12.2, pal.emerald_fg))
                                                            .fill(pal.emerald)
                                                            .stroke(Stroke::NONE);
                                                        if ui.add(ab).clicked() {
                                                            apply_ret_idx = Some(idx);
                                                        }
                                                        if ui.button("Remove").clicked() {
                                                            dismiss_ret_idx = Some(idx);
                                                        }
                                                    });
                                                });
                                        }
                                        if let Some(i) = apply_ret_idx {
                                            self.apply_extracted_doc(i);
                                        }
                                        if let Some(i) = dismiss_ret_idx {
                                            self.docs_inbox.remove(i);
                                        }
                                    });

                                    if self.country == CountryMode::Us2026 {
                                        let ret_sum = summarize_us_retirement(
                                            &self.us.retirement_accounts,
                                            self.us.retirement_contrib_cents,
                                            self.us.age_band,
                                            self.us.filing_status == UsFilingStatus::MarriedFilingJointly,
                                        );
                                        wizard_card(ui, &pal, |ui| {
                                            ui.label(semi("Your Age Band (sets 2026 IRS Catch-Up Limits):", 13.5, pal.text_primary));
                                            ui.horizontal_wrapped(|ui| {
                                                for band in [UsAgeBand::Under50, UsAgeBand::Age50To59, UsAgeBand::Age60To63, UsAgeBand::Age64Plus] {
                                                    let active = self.us.age_band == band;
                                                    let b = egui::Button::new(semi(band.label(), 12.0, if active { pal.accent_fg } else { pal.text_secondary }))
                                                        .fill(if active { pal.accent } else { pal.bg_well });
                                                    if ui.add(b).clicked() {
                                                        self.us.age_band = band;
                                                    }
                                                }
                                            });
                                            ui.add_space(8.0);
                                            draw_cap_bar(ui, &pal, "Workplace 401(k) / 403(b) Combined Cap", ret_sum.workplace_401k_total, ret_sum.workplace_401k_limit);
                                            draw_cap_bar(ui, &pal, "Combined Traditional + Roth IRA Cap", ret_sum.ira_combined_total, ret_sum.ira_limit);
                                            for w in &ret_sum.warnings {
                                                egui::Frame::new()
                                                    .fill(pal.coral_bg)
                                                    .stroke(Stroke::new(1.0_f32, pal.coral))
                                                    .corner_radius(CornerRadius::same(8))
                                                    .inner_margin(Margin::same(10))
                                                    .show(ui, |ui| {
                                                        ui.add(egui::Label::new(semi(w, 12.2, pal.coral)).wrap());
                                                    });
                                                ui.add_space(4.0);
                                            }
                                        });

                                        wizard_card(ui, &pal, |ui| {
                                            ui.label(h2("Your Accounts & Plans", &pal));
                                            ui.horizontal_wrapped(|ui| {
                                                for kind in UsPlanKind::ALL {
                                                    if ui.button(format!("+ {}", kind.label())).clicked() {
                                                        self.us.retirement_accounts.push(UsRetirementAccount {
                                                            institution: String::new(),
                                                            kind,
                                                            amount_cents: 0,
                                                        });
                                                    }
                                                }
                                            });
                                            ui.add_space(8.0);
                                            if self.us.retirement_accounts.is_empty() {
                                                ui.label(body_txt("Click any '+ Add' button above to track multiple 401(k)s, IRAs, Solo 401(k)s, or HSAs.", 13.0, pal.text_dim));
                                            } else {
                                                let mut remove_idx = None;
                                                for (idx, acc) in self.us.retirement_accounts.iter_mut().enumerate() {
                                                    egui::Frame::new()
                                                        .fill(pal.bg_well)
                                                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                                        .corner_radius(CornerRadius::same(9))
                                                        .inner_margin(Margin::same(10))
                                                        .show(ui, |ui| {
                                                            ui.set_width(ui.available_width());
                                                            ui.horizontal_wrapped(|ui| {
                                                                pill(ui, acc.kind.label(), pal.accent, pal.accent_bg);
                                                                ui.add(
                                                                    egui::TextEdit::singleline(&mut acc.institution)
                                                                        .hint_text("Institution / Employer")
                                                                        .margin(Margin::symmetric(8, 5))
                                                                        .desired_width(170.0)
                                                                        .vertical_align(egui::Align::Center),
                                                                );
                                                                let mut d = (acc.amount_cents as f64) / 100.0;
                                                                if ui.add_sized([120.0, 28.0], egui::DragValue::new(&mut d).speed(100.0).range(0.0..=500_000.0).prefix("$").fixed_decimals(0)).changed() {
                                                                    acc.amount_cents = (d * 100.0).round() as i64;
                                                                }
                                                                if ui.button("Remove").clicked() {
                                                                    remove_idx = Some(idx);
                                                                }
                                                            });
                                                            ui.label(body_txt(acc.kind.short_rule(), 11.5, pal.text_dim));
                                                        });
                                                    ui.add_space(6.0);
                                                }
                                                if let Some(i) = remove_idx {
                                                    self.us.retirement_accounts.remove(i);
                                                }
                                            }
                                        });
                                    } else {
                                        let earned = self.ca.employment_t4_cents + ca_res.net_business_income.cents.max(0);
                                        let ret_sum = summarize_ca_retirement(
                                            &self.ca.retirement_accounts,
                                            self.ca.rrsp_fhsa_contrib_cents,
                                            self.ca.noa_rrsp_limit_cents,
                                            earned,
                                        );
                                        wizard_card(ui, &pal, |ui| {
                                            dollar_row(ui, &pal, "Your 2026 RRSP Deduction Limit (from CRA NOA)", "Default CA$33,810 max new room; enter your exact NOA limit", &mut self.ca.noa_rrsp_limit_cents, "CA$");
                                            draw_cap_bar(ui, &pal, "Combined RRSPs (Personal + Group + Spousal)", ret_sum.rrsp_total, ret_sum.rrsp_limit);
                                            draw_cap_bar(ui, &pal, "FHSA (Separate from RRSP — $8k/yr, $16k max w/ carryforward)", ret_sum.fhsa_total, Money::from_dollars(16_000, Currency::CAD));
                                            ui.horizontal_wrapped(|ui| {
                                                pill(ui, &format!("Deducted Today: {}", ret_sum.total_deduction_today), pal.emerald, pal.emerald_bg);
                                                if ret_sum.dpsp_pa_total.cents > 0 {
                                                    pill(ui, &format!("DPSP PA: {} (not double-counted)", ret_sum.dpsp_pa_total), pal.sky_blue, pal.sky_blue_bg);
                                                }
                                                pill(ui, &format!("Est. 2027 New RRSP Room: {}", ret_sum.projected_2027_rrsp_new_room), pal.text_secondary, pal.bg_well);
                                            });
                                            for w in &ret_sum.warnings {
                                                ui.add_space(6.0);
                                                egui::Frame::new()
                                                    .fill(pal.coral_bg)
                                                    .stroke(Stroke::new(1.0_f32, pal.coral))
                                                    .corner_radius(CornerRadius::same(8))
                                                    .inner_margin(Margin::same(10))
                                                    .show(ui, |ui| {
                                                        ui.add(egui::Label::new(semi(w, 12.2, pal.coral)).wrap());
                                                    });
                                            }
                                        });

                                        wizard_card(ui, &pal, |ui| {
                                            ui.label(h2("Your RRSP, FHSA, DPSP & Pension Accounts", &pal));
                                            ui.horizontal_wrapped(|ui| {
                                                for kind in CaPlanKind::ALL {
                                                    if ui.button(format!("+ {}", kind.label())).clicked() {
                                                        self.ca.retirement_accounts.push(CaRetirementAccount {
                                                            institution: String::new(),
                                                            kind,
                                                            amount_cents: 0,
                                                        });
                                                    }
                                                }
                                            });
                                            ui.add_space(8.0);
                                            if self.ca.retirement_accounts.is_empty() {
                                                ui.label(body_txt("Click any '+ Add' button above to add Wealthsimple RRSP, Sun Life Group RRSP/DPSP, Questrade Spousal RRSP, FHSA, or RPP.", 13.0, pal.text_dim));
                                            } else {
                                                let mut remove_idx = None;
                                                for (idx, acc) in self.ca.retirement_accounts.iter_mut().enumerate() {
                                                    egui::Frame::new()
                                                        .fill(pal.bg_well)
                                                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                                        .corner_radius(CornerRadius::same(9))
                                                        .inner_margin(Margin::same(10))
                                                        .show(ui, |ui| {
                                                            ui.set_width(ui.available_width());
                                                            ui.horizontal_wrapped(|ui| {
                                                                pill(ui, acc.kind.label(), pal.accent, pal.accent_bg);
                                                                ui.add(
                                                                    egui::TextEdit::singleline(&mut acc.institution)
                                                                        .hint_text("e.g. Sun Life / Wealthsimple")
                                                                        .margin(Margin::symmetric(8, 5))
                                                                        .desired_width(170.0)
                                                                        .vertical_align(egui::Align::Center),
                                                                );
                                                                let mut d = (acc.amount_cents as f64) / 100.0;
                                                                if ui.add_sized([120.0, 28.0], egui::DragValue::new(&mut d).speed(100.0).range(0.0..=500_000.0).prefix("CA$").fixed_decimals(0)).changed() {
                                                                    acc.amount_cents = (d * 100.0).round() as i64;
                                                                }
                                                                if ui.button("Remove").clicked() {
                                                                    remove_idx = Some(idx);
                                                                }
                                                            });
                                                            ui.label(body_txt(acc.kind.short_rule(), 11.5, pal.text_dim));
                                                        });
                                                    ui.add_space(6.0);
                                                }
                                                if let Some(i) = remove_idx {
                                                    self.ca.retirement_accounts.remove(i);
                                                }
                                            }
                                        });
                                    }
                                }

                                WizardStep::SelfEmployment => {
                                    ui.label(h1("Self-Employment & Sole Proprietor Income", &pal));
                                    ui.label(body_txt("Unincorporated freelance / side-business revenue & legitimate write-offs (Schedule C / Form T2125).", 14.0, pal.text_secondary));
                                    ui.add_space(12.0);
                                    wizard_card(ui, &pal, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(h2("Business Revenue & Write-Offs", &pal));
                                            if ui.button("Load Sample Creator CSV").clicked() {
                                                self.load_sample_creator_csv();
                                            }
                                        });
                                        ui.add_space(8.0);
                                        match self.country {
                                            CountryMode::Us2026 => {
                                                dollar_row(ui, &pal, "Gross Receipts (1099-NEC / Invoices)", "Schedule C Line 1", &mut self.us.freelance_gross_cents, "$");
                                                ui.separator();
                                                dollar_row(ui, &pal, "Hardware & Equipment", "", &mut self.us.expenses.hardware_equipment_cents, "$");
                                                dollar_row(ui, &pal, "Software, Cloud & AI", "", &mut self.us.expenses.software_cloud_cents, "$");
                                                dollar_row(ui, &pal, "Home Office / Studio", "", &mut self.us.expenses.home_studio_cents, "$");
                                                dollar_row(ui, &pal, "Contractors", "", &mut self.us.expenses.contractors_cents, "$");
                                                dollar_row(ui, &pal, "Platform & Payment Fees", "", &mut self.us.expenses.platform_fees_cents, "$");
                                                dollar_row(ui, &pal, "Other Business Expenses", "", &mut self.us.expenses.other_cents, "$");
                                                dollar_row(ui, &pal, "Your Own Health Insurance", "Only if you couldn't join a plan through a job", &mut self.us.se_health_insurance_cents, "$");
                                            }
                                            CountryMode::Ca2026 => {
                                                dollar_row(ui, &pal, "Gross Business Revenue (CAD)", "Form T2125", &mut self.ca.freelance_gross_cents, "CA$");
                                                ui.separator();
                                                dollar_row(ui, &pal, "Hardware & Equipment", "", &mut self.ca.expenses.hardware_equipment_cents, "CA$");
                                                dollar_row(ui, &pal, "Software, Cloud & AI", "", &mut self.ca.expenses.software_cloud_cents, "CA$");
                                                dollar_row(ui, &pal, "Home Office / Studio", "", &mut self.ca.expenses.home_studio_cents, "CA$");
                                                dollar_row(ui, &pal, "Contractors", "", &mut self.ca.expenses.contractors_cents, "CA$");
                                                dollar_row(ui, &pal, "Platform & Payment Fees", "", &mut self.ca.expenses.platform_fees_cents, "CA$");
                                                dollar_row(ui, &pal, "Other Business Expenses", "", &mut self.ca.expenses.other_cents, "CA$");
                                            }
                                            CountryMode::CrossBorder => {
                                                dollar_row(ui, &pal, "Hardware / Equipment (USD)", "", &mut self.cb.expenses_usd.hardware_equipment_cents, "US$");
                                                dollar_row(ui, &pal, "Software / Cloud / AI (USD)", "", &mut self.cb.expenses_usd.software_cloud_cents, "US$");
                                                dollar_row(ui, &pal, "Contractors (USD)", "", &mut self.cb.expenses_usd.contractors_cents, "US$");
                                                dollar_row(ui, &pal, "Platform Fees (USD)", "", &mut self.cb.expenses_usd.platform_fees_cents, "US$");
                                            }
                                        }
                                    });
                                }

                                WizardStep::MaximizeRefund => {
                                    ui.label(h1("TaxCraft Intelligence — Maximize Your Return", &pal));
                                    ui.label(body_txt("Proactive, deterministic savings strategies computed directly from your live 2026 tax brackets.", 14.0, pal.text_secondary));
                                    ui.add_space(12.0);

                                    // Hero Intelligence Summary Banner
                                    if intel_report.total_potential_savings.cents > 0 {
                                        egui::Frame::new()
                                            .fill(pal.emerald_bg)
                                            .stroke(Stroke::new(1.5_f32, pal.emerald))
                                            .corner_radius(CornerRadius::same(12))
                                            .inner_margin(Margin::same(16))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal_wrapped(|ui| {
                                                    pill(ui, "REFUND MAXIMIZER", pal.emerald, pal.bg_card);
                                                    ui.label(semi(
                                                        format!(
                                                            "Found up to {} in additional 2026 tax savings!",
                                                            intel_report.total_potential_savings
                                                        ),
                                                        15.5,
                                                        pal.emerald,
                                                    ));
                                                });
                                            });
                                        ui.add_space(12.0);
                                    }

                                    let mut pending_action: Option<OptimizerAction> = None;
                                    wizard_card(ui, &pal, |ui| {
                                        ui.label(h2("Personalized Tax-Saving Recommendations", &pal));
                                        ui.add_space(8.0);
                                        if intel_report.recommendations.is_empty() {
                                            ui.label(body_txt(
                                                "Enter your income in the previous steps (or click 'Load Demo Numbers' on Start) and TaxCraft Intelligence will pinpoint exact bracket-drop contributions, entity strategies, and missed credits.",
                                                13.5,
                                                pal.text_secondary,
                                            ));
                                        } else {
                                            for rec in &intel_report.recommendations {
                                                egui::Frame::new()
                                                    .fill(pal.bg_well)
                                                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                                    .corner_radius(CornerRadius::same(10))
                                                    .inner_margin(Margin::same(14))
                                                    .show(ui, |ui| {
                                                        ui.set_width(ui.available_width());
                                                        ui.horizontal_wrapped(|ui| {
                                                            pill(ui, &rec.tag, pal.accent, pal.accent_bg);
                                                            if rec.estimated_savings.cents > 0 {
                                                                pill(ui, &format!("Saves {}", rec.estimated_savings), pal.emerald, pal.emerald_bg);
                                                            }
                                                        });
                                                        ui.add_space(6.0);
                                                        ui.label(semi(&rec.title, 14.5, pal.text_primary));
                                                        ui.add_space(2.0);
                                                        ui.add(egui::Label::new(body_txt(&rec.explanation, 12.8, pal.text_secondary)).wrap());
                                                        if let Some(act_lbl) = &rec.action_label {
                                                            ui.add_space(4.0);
                                                            let b = egui::Button::new(semi(act_lbl, 12.8, pal.emerald_fg))
                                                                .fill(pal.emerald)
                                                                .stroke(Stroke::NONE);
                                                            if ui.add(b).clicked() {
                                                                pending_action = Some(rec.action.clone());
                                                            }
                                                        }
                                                    });
                                                ui.add_space(8.0);
                                            }
                                        }
                                    });
                                    if let Some(act) = pending_action {
                                        self.apply_optimizer_action(act);
                                    }

                                    // Interactive Proactive Tax Planning "What-If" Sandbox
                                    if self.scope != FilingScope::Business && self.country != CountryMode::CrossBorder {
                                        wizard_card(ui, &pal, |ui| {
                                            let is_ca = self.country == CountryMode::Ca2026;
                                            let cur = if is_ca { Currency::CAD } else { Currency::USD };
                                            let sym = if is_ca { "CA$" } else { "$" };
                                            pill(ui, "PROACTIVE WHAT-IF SANDBOX", pal.sky_blue, pal.sky_blue_bg);
                                            ui.add_space(6.0);
                                            ui.label(h2(
                                                if is_ca {
                                                    "5-Year RRSP vs. TFSA, Capital Gains & Pension-Splitting Simulator"
                                                } else {
                                                    "5-Year Traditional vs. Roth & Capital Gains Timing Simulator"
                                                },
                                                &pal,
                                            ));
                                            ui.add(egui::Label::new(body_txt("Drag the sliders to test multi-year tax strategies without touching your actual return until you click Apply.", 12.5, pal.text_dim)).wrap());
                                            ui.add_space(10.0);

                                            // 1. Extra Retirement Contribution & 5-Year RRSP vs TFSA / Trad vs Roth
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(semi(if is_ca { "Test extra RRSP / FHSA:" } else { "Test extra Trad 401(k) / IRA:" }, 13.0, pal.text_primary));
                                                fitted_slider(ui, egui::Slider::new(&mut self.sim_extra_ret_dollars, 0.0..=35_000.0).step_by(500.0).prefix(sym));
                                            });
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(body_txt("Expected retirement marginal tax rate:", 12.2, pal.text_secondary));
                                                fitted_slider(ui, egui::Slider::new(&mut self.sim_retire_rate_pct, 10.0..=50.0).step_by(1.0).suffix("%"));
                                            });

                                            let extra_ret_c = (self.sim_extra_ret_dollars * 100.0).round() as i64;
                                            let extra_cg_c = (self.sim_extra_cap_gain_dollars * 100.0).round() as i64;
                                            let (ret_saved, cg_extra_tax, sim_marginal_bps) = if is_ca {
                                                let mut s1 = self.ca.clone();
                                                s1.rrsp_fhsa_contrib_cents += extra_ret_c;
                                                let d1 = WhatIfDiff::compute("", &ca_res, &calculate_ca_2026(&s1));
                                                let mut s2 = self.ca.clone();
                                                s2.capital_gains_cents += extra_cg_c;
                                                let r2 = calculate_ca_2026(&s2);
                                                let cg_tax = r2.total_tax.sub(ca_res.total_tax).max_zero();
                                                (d1.tax_saved, cg_tax, r2.marginal_rate_bps)
                                            } else {
                                                let mut s1 = self.us.clone();
                                                s1.retirement_contrib_cents += extra_ret_c;
                                                let d1 = WhatIfDiff::compute("", &us_res, &calculate_us_2026(&s1));
                                                let mut s2 = self.us.clone();
                                                s2.long_term_cap_gains_cents += extra_cg_c;
                                                let r2 = calculate_us_2026(&s2);
                                                let cg_tax = r2.total_tax.sub(us_res.total_tax).max_zero();
                                                (d1.tax_saved, cg_tax, r2.marginal_rate_bps)
                                            };

                                            // 5-year compounding @ 7% annual growth: RRSP (pre-tax + reinvested refund, taxed at retire_rate) vs TFSA (after-tax, 0% withdrawal tax)
                                            let growth_5yr = 1.40255173_f64; // (1.07)^5
                                            let cur_rate = (active_result.marginal_rate_bps as f64 / 10_000.0).clamp(0.0, 0.60);
                                            let ret_rate = (self.sim_retire_rate_pct / 100.0).clamp(0.0, 0.60);
                                            let rrsp_5yr_after_tax = Money::from_cents((self.sim_extra_ret_dollars * growth_5yr * (1.0 - ret_rate) * 100.0).round() as i64, cur);
                                            let tfsa_5yr_after_tax = Money::from_cents((self.sim_extra_ret_dollars * (1.0 - cur_rate) * growth_5yr * 100.0).round() as i64, cur);
                                            let rrsp_wins = rrsp_5yr_after_tax.cents >= tfsa_5yr_after_tax.cents;

                                            ui.add_space(4.0);
                                            ui.horizontal_wrapped(|ui| {
                                                pill(ui, &format!("2026 Tax Saved Today: {ret_saved}"), pal.emerald, pal.emerald_bg);
                                                pill(
                                                    ui,
                                                    &format!(
                                                        "5-Yr Winner: {} ({} vs {})",
                                                        if is_ca { if rrsp_wins { "RRSP" } else { "TFSA" } } else if rrsp_wins { "Traditional" } else { "Roth" },
                                                        rrsp_5yr_after_tax,
                                                        tfsa_5yr_after_tax
                                                    ),
                                                    pal.accent,
                                                    pal.accent_bg,
                                                );
                                                if extra_ret_c > 0 && ui.button("Apply Contribution").clicked() {
                                                    if is_ca {
                                                        self.apply_optimizer_action(OptimizerAction::AddCaRrsp(extra_ret_c));
                                                    } else {
                                                        self.apply_optimizer_action(OptimizerAction::AddUsRetirement(extra_ret_c));
                                                    }
                                                }
                                            });

                                            ui.add_space(8.0);
                                            ui.separator();
                                            ui.add_space(6.0);

                                            // 2. Capital Gains Timing Simulator
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(semi("Simulate realizing extra capital gains this year:", 13.0, pal.text_primary));
                                                fitted_slider(ui, egui::Slider::new(&mut self.sim_extra_cap_gain_dollars, 0.0..=50_000.0).step_by(1_000.0).prefix(sym));
                                            });
                                            if extra_cg_c > 0 {
                                                let eff_cg_pct = (cg_extra_tax.cents as f64 / extra_cg_c as f64) * 100.0;
                                                ui.horizontal_wrapped(|ui| {
                                                    pill(ui, &format!("Extra 2026 Tax: {cg_extra_tax} ({eff_cg_pct:.1}% effective)"), pal.coral, pal.coral_bg);
                                                    pill(ui, &format!("New Marginal Rate: {:.1}%", sim_marginal_bps as f64 / 100.0), pal.text_secondary, pal.bg_well);
                                                });
                                            }

                                            // 3. Canada Eligible Pension Splitting Estimator
                                            if is_ca {
                                                ui.add_space(8.0);
                                                ui.separator();
                                                ui.add_space(6.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(semi("Canada Pension Splitting (split up to 50% with lower-bracket spouse):", 13.0, pal.text_primary));
                                                    fitted_slider(ui, egui::Slider::new(&mut self.sim_pension_split_dollars, 0.0..=40_000.0).step_by(1_000.0).prefix("CA$"));
                                                });
                                                if self.sim_pension_split_dollars > 0.0 {
                                                    let split_c = (self.sim_pension_split_dollars * 100.0).round() as i64;
                                                    let mut reduced = self.ca.clone();
                                                    reduced.employment_t4_cents = (reduced.employment_t4_cents - split_c).max(0);
                                                    let tax_drop = ca_res.total_tax.sub(calculate_ca_2026(&reduced).total_tax).max_zero();
                                                    // Spouse in lowest combined bracket (~19.1% in BC/ON) pays tax on the shifted slice
                                                    let spouse_tax = Money::from_cents(split_c, Currency::CAD).mul_bps(1_910);
                                                    let net_family_save = tax_drop.sub(spouse_tax).max_zero();
                                                    pill(
                                                        ui,
                                                        &format!("Est. Family Savings (Form T1032): ~{net_family_save}/yr"),
                                                        pal.emerald,
                                                        pal.emerald_bg,
                                                    );
                                                }
                                            }
                                        });
                                    }

                                    wizard_card(ui, &pal, |ui| {
                                        ui.label(h2("Where Every Dollar Goes", &pal));
                                        ui.add_space(6.0);
                                        draw_breakdown_bar(ui, &pal, active_result, active_biz_exp);
                                    });
                                }

                                WizardStep::ReviewAndFile => {
                                    ui.label(h1("Review & File", &pal));
                                    ui.label(body_txt(
                                        if IS_WEB {
                                            "No filing fees, no upgrade tiers, no accounts. Everything runs in your browser tab—your tax numbers never leave it."
                                        } else {
                                            "No filing fees, no upgrade tiers, no accounts. Your tax data stays on your machine."
                                        },
                                        14.0,
                                        pal.text_secondary,
                                    ));
                                    ui.add_space(12.0);
                                    self.render_coverage(ui, &pal, active_result);

                                    wizard_card(ui, &pal, |ui| {
                                        let export_pdf_card = |ui: &mut egui::Ui, clicked: &mut bool| {
                                            egui::Frame::new()
                                                .fill(pal.bg_well)
                                                .stroke(Stroke::new(1.0_f32, pal.emerald.gamma_multiply(0.6)))
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::same(14))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    pill(ui, "PRINT OR SAVE", pal.emerald, pal.emerald_bg);
                                                    ui.add_space(6.0);
                                                    ui.label(semi("Multi-Page PDF", 15.5, pal.text_primary));
                                                    ui.add(egui::Label::new(body_txt("Full schedule + Form 8949 / Sched 3 ledger for printing & records.", 12.0, pal.text_secondary)).wrap());
                                                    ui.add_space(10.0);
                                                    let b = egui::Button::new(semi("Export PDF", 13.0, pal.emerald_fg))
                                                        .fill(pal.emerald)
                                                        .stroke(Stroke::NONE);
                                                    if ui.add_sized([ui.available_width(), 34.0], b).clicked() {
                                                        *clicked = true;
                                                    }
                                                });
                                        };
                                        let export_bundle_card = |ui: &mut egui::Ui, clicked: &mut bool| {
                                            egui::Frame::new()
                                                .fill(pal.accent_bg)
                                                .stroke(Stroke::new(1.5_f32, pal.accent))
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::same(14))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    pill(ui, "DATA EXPORT", pal.accent, pal.bg_card);
                                                    ui.add_space(6.0);
                                                    ui.label(semi("Return Data File", 15.5, pal.accent));
                                                    ui.add(egui::Label::new(body_txt("Your numbers in one data file. The IRS and CRA do not accept this file.", 12.0, pal.text_primary)).wrap());
                                                    ui.add_space(10.0);
                                                    let b = egui::Button::new(semi("Export Data File", 13.0, pal.accent_fg))
                                                        .fill(pal.accent)
                                                        .stroke(Stroke::NONE);
                                                    if ui.add_sized([ui.available_width(), 34.0], b).clicked() {
                                                        *clicked = true;
                                                    }
                                                });
                                        };
                                        let save_card = |ui: &mut egui::Ui, clicked: &mut bool| {
                                            egui::Frame::new()
                                                .fill(pal.bg_well)
                                                .stroke(Stroke::new(1.0_f32, pal.border_strong))
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::same(14))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    pill(ui, "OWN YOUR FILE", pal.sky_blue, pal.sky_blue_bg);
                                                    ui.add_space(6.0);
                                                    ui.label(semi("Save Locally", 15.5, pal.text_primary));
                                                    ui.add(egui::Label::new(body_txt(
                                                        if IS_WEB {
                                                            "Downloads .tcreturn.json straight from your browser—nothing saved on any server."
                                                        } else {
                                                            "Keep a copy on this computer for next year."
                                                        },
                                                        12.0,
                                                        pal.text_secondary,
                                                    )).wrap());
                                                    ui.add_space(10.0);
                                                    if ui.add_sized([ui.available_width(), 34.0], egui::Button::new("Save Return")).clicked() {
                                                        *clicked = true;
                                                    }
                                                });
                                        };

                                        let mut do_pdf = false;
                                        let mut do_bundle = false;
                                        let mut do_save = false;
                                        if ui.available_width() >= 560.0 {
                                            text_columns(ui, 3, |cols| {
                                                export_pdf_card(&mut cols[0], &mut do_pdf);
                                                export_bundle_card(&mut cols[1], &mut do_bundle);
                                                save_card(&mut cols[2], &mut do_save);
                                            });
                                        } else {
                                            export_pdf_card(ui, &mut do_pdf);
                                            ui.add_space(8.0);
                                            export_bundle_card(ui, &mut do_bundle);
                                            ui.add_space(8.0);
                                            save_card(ui, &mut do_save);
                                        }
                                        if do_pdf {
                                            self.export_free_pdf(&active_taxpayer, active_result);
                                        }
                                        if do_bundle {
                                            self.save_local_return();
                                            self.toast = Some((
                                                if IS_WEB {
                                                    "Downloaded your return data file. It isn't something you can file.".into()
                                                } else {
                                                    "Saved your return data file on this computer. It isn't something you can file.".into()
                                                },
                                                ToastKind::Success,
                                            ));
                                        }
                                        if do_save {
                                            self.save_local_return();
                                        }
                                    });

                                    self.render_filing_guide(ui, &pal);

                                    // Encrypted Local Vault (.tcreturn.enc — Argon2id + AES-256-GCM)
                                    wizard_card(ui, &pal, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            pill(ui, "AES-256-GCM + ARGON2ID", pal.emerald, pal.emerald_bg);
                                            ui.label(h2("Encrypted Local Vault (.tcreturn.enc)", &pal));
                                        });
                                        ui.add(egui::Label::new(body_txt("Lock your tax return on disk with a passphrase so even if your laptop or backup drive is stolen, your SIN/SSN and income stay cryptographically sealed.", 12.5, pal.text_secondary)).wrap());
                                        ui.add_space(8.0);
                                        ui.horizontal_wrapped(|ui| {
                                            let w = ui.available_width().min(280.0).max(150.0);
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.vault_passphrase)
                                                    .password(true)
                                                    .hint_text("Vault passphrase (min 4 chars)")
                                                    .margin(Margin::symmetric(10, 7))
                                                    .desired_width(w)
                                                    .vertical_align(egui::Align::Center),
                                            );
                                            let lock_btn = egui::Button::new(semi("Save Encrypted Vault", 12.8, pal.emerald_fg))
                                                .fill(pal.emerald)
                                                .stroke(Stroke::NONE);
                                            if ui.add(lock_btn).clicked() {
                                                self.save_encrypted_vault();
                                            }
                                            if ui.button("Open Encrypted Vault...").clicked() {
                                                self.pick_encrypted_vault(ctx);
                                            }
                                        });
                                    });

                                    wizard_card(ui, &pal, |ui| {
                                        ui.label(h2("Complete Line-by-Line Audit Schedule", &pal));
                                        ui.add_space(6.0);
                                        self.render_line_schedule(ui, &pal, active_result);
                                    });
                                }
                            }
                        });
                    });
                });
            });

        if hovering {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_scrim"),
            ));
            let scrim = if self.theme == ThemeMode::Light {
                Color32::from_rgba_unmultiplied(245, 247, 250, 232)
            } else {
                Color32::from_rgba_unmultiplied(13, 15, 20, 218)
            };
            painter.rect_filled(screen, CornerRadius::ZERO, scrim);
            let inner = screen.shrink(40.0);
            painter.rect_stroke(
                inner,
                CornerRadius::same(16),
                Stroke::new(3.0_f32, pal.accent),
                egui::StrokeKind::Inside,
            );
            painter.text(
                inner.center(),
                egui::Align2::CENTER_CENTER,
                "Drop to read your slips\nFiles stay on this device",
                FontId::new(22.0, semibold_family()),
                pal.accent,
            );
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_private_file(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| e.to_string())?;
        f.write_all(bytes).map_err(|e| e.to_string())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
fn trigger_browser_download(filename: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    let window = web_sys::window().ok_or("No browser window")?;
    let document = window.document().ok_or("No document")?;
    let u8_array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&u8_array);
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag)
        .map_err(|_| "Blob creation failed")?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| "Object URL failed")?;
    let anchor: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(|_| "Anchor creation failed")?
        .dyn_into()
        .map_err(|_| "Anchor cast failed")?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("TaxCraft panic: {info}\n");
        eprintln!("{msg}");
        let _ = std::fs::write(std::env::temp_dir().join("taxcraft-crash.log"), msg);
    }));
    let app_icon = Arc::new(egui::IconData {
        rgba: APP_ICON_RGBA_128.to_vec(),
        width: 128,
        height: 128,
    });
    let options = eframe::NativeOptions {
        vsync: false,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 840.0])
            .with_min_inner_size([480.0, 520.0])
            .with_icon(app_icon)
            .with_app_id("app.taxcraft.desktop")
            .with_title("TaxCraft 2026 — Simple, Private US & Canada Taxes"),
        ..Default::default()
    };
    let res = eframe::run_native(
        "TaxCraft 2026",
        options,
        Box::new(|cc| {
            configure_fonts(&cc.egui_ctx);
            apply_theme_style(&cc.egui_ctx, ThemeMode::Dark);
            Ok(Box::new(TaxCraftApp::default()))
        }),
    );
    if let Err(ref e) = res {
        let _ = std::fs::write(
            std::env::temp_dir().join("taxcraft-crash.log"),
            format!("eframe error: {e}\n"),
        );
    }
    res
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("no window")
            .document()
            .expect("no document");
        let canvas = document
            .get_element_by_id("taxcraft_canvas")
            .expect("missing #taxcraft_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("#taxcraft_canvas must be a canvas");

        let web_options = eframe::WebOptions::default();
        let start_res = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| {
                    configure_fonts(&cc.egui_ctx);
                    apply_theme_style(&cc.egui_ctx, ThemeMode::Dark);
                    Ok(Box::new(TaxCraftApp::default()))
                }),
            )
            .await;

        if let Some(loader) = document.get_element_by_id("tc_loading") {
            match start_res {
                Ok(_) => loader.remove(),
                Err(e) => loader.set_inner_html(&format!(
                    "<p style='color:#dc2626;font-family:sans-serif'>TaxCraft failed to start WebGL/WASM: {e:?}</p>"
                )),
            }
        }
    });
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::write_private_file;

    #[test]
    fn saved_files_can_be_replaced_with_shorter_ones() {
        let path = std::env::temp_dir().join(format!("taxcraft-save-{}.json", std::process::id()));
        write_private_file(&path, b"a long first version").unwrap();
        write_private_file(&path, b"short").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"short");
        std::fs::remove_file(&path).unwrap();
    }
}
