use std::collections::HashMap;
use std::ffi::c_void;

use napi::bindgen_prelude::*;
use napi::{sys, JsValue};
use pdf_core::document::PdfNativeUnit;
use pdf_core::table::*;
use pdf_core::PdfPoints;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct TableJson {
    columns: Option<Vec<ColumnJson>>,
    column_styles: Option<HashMap<String, Value>>,
    styles: Option<Value>,
    alternate_rows_styles: Option<Value>,
    head_styles: Option<Value>,
    body_styles: Option<Value>,
    foot_styles: Option<Value>,
    head: Option<Vec<Vec<Value>>>,
    body: Option<Vec<Vec<Value>>>,
    foot: Option<Vec<Vec<Value>>>,
    start_x: Option<f32>,
    start_y: Option<f32>,
    position: Option<Vec<Option<f32>>>,
    theme: Option<String>,
    page_break: Option<String>,
    show_head: Option<String>,
    show_foot: Option<String>,
    margin: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ColumnJson {
    header: Option<String>,
    data_key: Option<String>,
}

fn points(value: f32, unit: PdfNativeUnit) -> CPdfNativePoints {
    CPdfNativePoints::new_state(value, unit, true)
}

fn unchanged(value: f32, unit: PdfNativeUnit) -> CPdfNativePoints {
    CPdfNativePoints::new_state(value, unit, false)
}

fn number(value: &Value) -> Option<f32> {
    value.as_f64().map(|v| v as f32)
}

/// CSS shorthand order, normalized to [top, right, bottom, left].
fn parse_box(value: &Value) -> Option<[f32; 4]> {
    if let Some(v) = number(value) {
        return Some([v; 4]);
    }
    let a: Vec<f32> = value.as_array()?.iter().filter_map(number).collect();
    match a.len() {
        1 => Some([a[0]; 4]),
        2 => Some([a[0], a[1], a[0], a[1]]),
        3 => Some([a[0], a[1], a[2], a[1]]),
        4 => Some([a[0], a[1], a[2], a[3]]),
        _ => None,
    }
}

fn parse_color(value: Option<&Value>) -> CPdfNativeColorOptional {
    let none = CPdfNativeColorOptional {
        kind: CPdfNativeColorOptionalType::None,
        data: CPdfNativeColorOptionalData { value: CPdfNativeColor { r: 0, g: 0, b: 0, a: 0 } },
    };
    let Some(value) = value else { return none };
    let color = if let Some(v) = value.as_f64() {
        let v = v as i32;
        CPdfNativeColor { r: v, g: v, b: v, a: 255 }
    } else if let Some(a) = value.as_array() {
        let c: Vec<i32> = a.iter().filter_map(|v| v.as_f64().map(|v| v as i32)).collect();
        match c.len() {
            3 => CPdfNativeColor { r: c[0], g: c[1], b: c[2], a: 255 },
            4 => CPdfNativeColor { r: c[0], g: c[1], b: c[2], a: c[3] },
            _ => return none,
        }
    } else {
        return none;
    };
    CPdfNativeColorOptional { kind: CPdfNativeColorOptionalType::Some, data: CPdfNativeColorOptionalData { value: color } }
}

fn parse_style(value: Option<&Value>, unit: PdfNativeUnit) -> Option<StyleDef> {
    let style = value?.as_object()?;
    let get = |k: &str| style.get(k).filter(|v| !v.is_null());
    let str_of = |k: &str| get(k).and_then(Value::as_str);
    let none_points = CPdfNativePointsOptional {
        kind: CPdfNativePointsOptionalType::None,
        data: CPdfNativePointsOptionalData { value: unchanged(0., unit) },
    };
    let padding = get("cellPadding").and_then(parse_box);
    let def = CStyleDef {
        font: match str_of("font") {
            Some("times") => PdfNativeFontFamily::Times,
            Some("courier") => PdfNativeFontFamily::Courier,
            _ => PdfNativeFontFamily::Helvetica,
        },
        font_style: match str_of("fontStyle") {
            Some("bold") => PdfNativeFontStyle::Bold,
            Some("italic") => PdfNativeFontStyle::Italic,
            Some("bolditalic") => PdfNativeFontStyle::BoldItalic,
            _ => PdfNativeFontStyle::Normal,
        },
        overflow: match str_of("overflow") {
            Some("ellipsize") => PdfNativeOverflow::Ellipsize,
            Some("visible") => PdfNativeOverflow::Visible,
            Some("hidden") => PdfNativeOverflow::Hidden,
            _ => PdfNativeOverflow::LineBreak,
        },
        fill_color: parse_color(get("fillColor")),
        text_color: parse_color(get("textColor")),
        cell_width: match get("cellWidth") {
            Some(Value::String(s)) if s == "wrap" => CCellWidth::wrap(),
            Some(v) if v.is_number() => CCellWidth::fixed(points(number(v).unwrap_or(0.), unit)),
            _ => CCellWidth::auto(),
        },
        min_cell_width: match get("minCellWidth").and_then(number) {
            Some(v) if v >= 0. => CPdfNativePointsOptional {
                kind: CPdfNativePointsOptionalType::Some,
                data: CPdfNativePointsOptionalData { value: points(v, unit) },
            },
            Some(_) => none_points,
            None => CPdfNativePointsOptional {
                kind: CPdfNativePointsOptionalType::Some,
                data: CPdfNativePointsOptionalData { value: CPdfNativePoints::new_state(10., PdfNativeUnit::Points, false) },
            },
        },
        min_cell_height: match get("minCellHeight").and_then(number) {
            Some(v) => points(v, unit),
            None => unchanged(0., unit),
        },
        horizontal_align: match str_of("horizontalAlign") {
            Some("center") => CHorizontalAlign::Center,
            Some("right") => CHorizontalAlign::Right,
            _ => CHorizontalAlign::Left,
        },
        vertical_align: match str_of("verticalAlign") {
            Some("middle") => CVerticalAlign::Middle,
            Some("bottom") => CVerticalAlign::Bottom,
            _ => CVerticalAlign::Top,
        },
        font_size: get("fontSize").and_then(number).unwrap_or(10.),
        cell_padding: match padding {
            Some([t, r, b, l]) => CPdfNativePadding {
                top: points(t, unit),
                right: points(r, unit),
                bottom: points(b, unit),
                left: points(l, unit),
            },
            None => CPdfNativePadding::all(CPdfNativePoints::new_state(10., PdfNativeUnit::Points, false)),
        },
        line_color: parse_color(get("lineColor")),
        line_width: get("lineWidth").and_then(number).unwrap_or(0.),
    };
    Some(def.into())
}

fn parse_rows(rows: Option<Vec<Vec<Value>>>, unit: PdfNativeUnit) -> Vec<Vec<TableCellOrString>> {
    let Some(rows) = rows else { return Vec::new() };
    rows.into_iter()
        .map(|row| {
            row.into_iter()
                .map(|cell| match cell {
                    Value::String(s) => TableCellOrString::String(s),
                    Value::Object(map) => {
                        let content = match map.get("content") {
                            Some(Value::String(s)) => s.clone(),
                            Some(Value::Null) | None => String::new(),
                            Some(other) => other.to_string(),
                        };
                        let span = |k: &str| map.get(k).and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
                        TableCellOrString::Cell(TableCell {
                            content,
                            row_span: span("rowSpan"),
                            col_span: span("colSpan"),
                            style: parse_style(map.get("style"), unit).unwrap_or_default(),
                        })
                    }
                    Value::Null => TableCellOrString::String(String::new()),
                    other => TableCellOrString::String(other.to_string()),
                })
                .collect()
        })
        .collect()
}

struct Callback {
    env: sys::napi_env,
    function: sys::napi_value,
}

impl Callback {
    fn new(env: &Env, value: Option<Unknown<'_>>) -> Option<Self> {
        let value = value?;
        (value.get_type().ok()? == ValueType::Function).then(|| Callback { env: env.raw(), function: value.raw() })
    }

    fn call(&self, arg: sys::napi_value) -> sys::napi_value {
        let mut undefined = std::ptr::null_mut();
        let mut result = std::ptr::null_mut();
        unsafe {
            sys::napi_get_undefined(self.env, &mut undefined);
            sys::napi_call_function(self.env, undefined, self.function, 1, &arg, &mut result);
        }
        result
    }
}

fn page_hook(callback: Callback) -> PdfNativeDrawPage {
    PdfNativeDrawPage::new(
        Box::new(move |index, x, y, _| {
            let mut obj = Object::from_raw(callback.env, std::ptr::null_mut());
            if let Ok(o) = Object::new(&Env::from_raw(callback.env)) {
                obj = o;
            }
            let _ = obj.set("index", index);
            let _ = obj.set("x", x as f64);
            let _ = obj.set("y", y as f64);
            callback.call(obj.raw());
        }),
        std::ptr::null_mut::<c_void>(),
    )
}

fn cell_hook(callback: Callback, will_draw: bool) -> PdfNativeDrawCell {
    PdfNativeDrawCell::new(
        will_draw,
        Box::new(move |info, _| {
            let env = Env::from_raw(callback.env);
            let Ok(mut obj) = Object::new(&env) else { return true };
            let content = info.get_content().to_string_lossy().into_owned();
            let section = match info.section {
                PdfNativeSection::Head => "head",
                PdfNativeSection::Body => "body",
                PdfNativeSection::Foot => "foot",
            };
            let _ = obj.set("section", section);
            let _ = obj.set("rowIndex", info.row_index);
            let _ = obj.set("columnIndex", info.column_index);
            let _ = obj.set("index", info.page_index);
            let _ = obj.set("x", info.x as f64);
            let _ = obj.set("y", info.y as f64);
            let _ = obj.set("width", info.width as f64);
            let _ = obj.set("height", info.height as f64);
            let _ = obj.set("colSpan", info.col_span);
            let _ = obj.set("rowSpan", info.row_span);
            let _ = obj.set("lineCount", info.line_count);
            let _ = obj.set("content", content.as_str());
            let result = callback.call(obj.raw());
            if !will_draw {
                return true;
            }
            if let Ok(Some(updated)) = obj.get::<String>("content") {
                if updated != content {
                    info.replace_content(PdfNativeCellRenderInfoContent::new(&updated));
                }
            }
            if result.is_null() {
                return true;
            }
            let mut kind = sys::ValueType::napi_undefined;
            unsafe { sys::napi_typeof(callback.env, result, &mut kind) };
            if kind != sys::ValueType::napi_boolean {
                return true;
            }
            let mut value = true;
            unsafe { sys::napi_get_value_bool(callback.env, result, &mut value) };
            value
        }),
        std::ptr::null_mut::<c_void>(),
    )
}

/// Builds a table from the options object the JS layer serialized. Hooks are called
/// synchronously while the table is drawn, on the calling (JS) thread.
pub(crate) fn build(env: &Env, json: &str, unit: PdfNativeUnit, hooks: [Option<Unknown<'_>>; 4]) -> Result<PdfTable> {
    let t: TableJson = serde_json::from_str(json).map_err(|e| Error::from_reason(format!("invalid table options: {e}")))?;
    let mut table = PdfTable::default();
    table.columns = t
        .columns
        .map(|c| c.into_iter().map(|c| ColumnDef { header: c.header, data_key: c.data_key }).collect());
    table.column_styles = t.column_styles.map(|styles| {
        styles
            .into_iter()
            .filter_map(|(key, style)| {
                let key = match key.parse::<usize>() {
                    Ok(index) => ColumnKey::Index(index),
                    Err(_) => ColumnKey::DataKey(key),
                };
                parse_style(Some(&style), unit).map(|s| (key, s))
            })
            .collect()
    });
    table.styles = parse_style(t.styles.as_ref(), unit);
    table.alternate_row_styles = parse_style(t.alternate_rows_styles.as_ref(), unit);
    table.head_styles = parse_style(t.head_styles.as_ref(), unit);
    table.body_styles = parse_style(t.body_styles.as_ref(), unit);
    table.foot_styles = parse_style(t.foot_styles.as_ref(), unit);
    table.head = parse_rows(t.head, unit);
    table.body = parse_rows(t.body, unit);
    table.foot = parse_rows(t.foot, unit);

    let mut position = (t.start_x, t.start_y);
    if let Some(p) = t.position {
        if let Some(Some(x)) = p.first() {
            position.0 = Some(*x);
        }
        if let Some(Some(y)) = p.get(1) {
            position.1 = Some(*y);
        }
    }
    if position.0.is_some() || position.1.is_some() {
        table.position = (points(position.0.unwrap_or(0.), unit).into(), points(position.1.unwrap_or(0.), unit).into());
    }
    table.theme = match t.theme.as_deref() {
        Some("grid") => PdfNativeTableTheme::Grid,
        Some("plain") | Some("Plain") => PdfNativeTableTheme::Plain,
        _ => PdfNativeTableTheme::Striped,
    };
    table.page_break = match t.page_break.as_deref() {
        Some("avoid") => PdfNativePageBreak::Avoid,
        Some("always") => PdfNativePageBreak::Always,
        _ => PdfNativePageBreak::Auto,
    };
    table.show_head = match t.show_head.as_deref() {
        Some("firstPage") => PdfNativeShowHead::FirstPage,
        Some("never") => PdfNativeShowHead::Never,
        _ => PdfNativeShowHead::EveryPage,
    };
    table.show_foot = match t.show_foot.as_deref() {
        Some("lastPage") => PdfNativeShowFoot::LastPage,
        Some("never") => PdfNativeShowFoot::Never,
        _ => PdfNativeShowFoot::EveryPage,
    };
    if let Some([top, right, bottom, left]) = t.margin.as_ref().and_then(parse_box) {
        table.margin = CPdfNativeMargin {
            top: points(top, unit),
            right: points(right, unit),
            bottom: points(bottom, unit),
            left: points(left, unit),
        };
    } else {
        table.margin = CPdfNativeMargin::all(unchanged(40., unit));
    }

    let [will_page, did_page, will_cell, did_cell] = hooks;
    table.will_draw_page = Callback::new(env, will_page).map(page_hook);
    table.did_draw_page = Callback::new(env, did_page).map(page_hook);
    table.will_draw_cell = Callback::new(env, will_cell).map(|c| cell_hook(c, true));
    table.did_draw_cell = Callback::new(env, did_cell).map(|c| cell_hook(c, false));
    Ok(table)
}

pub(crate) fn to_units(value: PdfPoints, unit: PdfNativeUnit) -> f64 {
    pdf_core::utils::to_unit(value, unit) as f64
}
