//! Versioned catalog mapping LCSC/EasyEDA S2 attributes to category table columns.
//!
//! Only rules whose target column actually exists in the target table (from
//! `information_schema` introspection) are applied. Values that are ambiguous or
//! absent are intentionally left blank for manual/datasheet confirmation.

pub const CATALOG_VERSION: &str = "2026-12-22.1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    Raw,
    CleanTolerance,
    PinCount,
    ConnectorRows,
}

#[derive(Debug, Clone, Copy)]
pub struct ParameterRule {
    /// Empty string means the rule applies to every category table.
    pub table: &'static str,
    pub column: &'static str,
    /// LCSC attribute keys in priority order.
    pub attributes: &'static [&'static str],
    pub transform: Transform,
    pub requires_datasheet_confirmation: bool,
}

const fn rule(
    table: &'static str,
    column: &'static str,
    attributes: &'static [&'static str],
) -> ParameterRule {
    ParameterRule {
        table,
        column,
        attributes,
        transform: Transform::Raw,
        requires_datasheet_confirmation: true,
    }
}

const fn rule_t(
    table: &'static str,
    column: &'static str,
    attributes: &'static [&'static str],
    transform: Transform,
) -> ParameterRule {
    ParameterRule {
        table,
        column,
        attributes,
        transform,
        requires_datasheet_confirmation: true,
    }
}

pub static PARAMETER_RULES: &[ParameterRule] = &[
    // ── Common technical columns ──
    rule(
        "",
        "工作温度",
        &[
            "Operating Temperature",
            "Operating Temperature Range",
            "Operating Junction Temperature Range",
            "工作温度",
            "工作温度范围",
        ],
    ),
    rule(
        "",
        "工作电压",
        &[
            "Voltage - Supply",
            "Supply Voltage",
            "Operating Voltage",
            "工作电压",
        ],
    ),
    // ── ic ──
    rule("ic", "CPU内核", &["CPU Core"]),
    rule("ic", "内核", &["CPU Core"]),
    rule(
        "ic",
        "CPU最大主频",
        &["CPU Maximum Speed", "Maximum Speed"],
    ),
    rule("ic", "最大主频", &["CPU Maximum Speed", "Maximum Speed"]),
    rule("ic", "主频", &["CPU Maximum Speed", "Maximum Speed"]),
    rule(
        "ic",
        "程序存储容量",
        &["Program Storage Size", "Flash Size"],
    ),
    rule(
        "ic",
        "程序存储器容量",
        &["Program Storage Size", "Flash Size"],
    ),
    rule("ic", "Flash容量", &["Program Storage Size", "Flash Size"]),
    rule("ic", "RAM大小", &["RAM Size"]),
    rule("ic", "RAM容量", &["RAM Size"]),
    rule("ic", "IO数量", &["Number of I/O"]),
    rule("ic", "I/O数量", &["Number of I/O"]),
    rule("ic", "ADC位数", &["ADC (Bit)"]),
    rule("ic", "位数", &["Core Size"]),
    rule("ic", "程序存储器类型", &["Program Memory Type"]),
    rule("ic", "EEPROM容量", &["EEPROM"]),
    // ── 电阻 ──
    rule_t(
        "电阻",
        "精度",
        &["Tolerance"],
        Transform::CleanTolerance,
    ),
    rule("电阻", "功率", &["Power(Watts)", "Power(W)", "Power Rating"]),
    rule(
        "电阻",
        "耐压",
        &["Overload Voltage (Max)", "Voltage Rating", "Working Voltage"],
    ),
    rule_t(
        "电阻",
        "温漂",
        &["Temperature Coefficient"],
        Transform::CleanTolerance,
    ),
    rule("电阻", "阻值", &["Resistance", "Resistance Value"]),
    // ── 电容 ──
    rule_t(
        "电容",
        "精度",
        &["Tolerance"],
        Transform::CleanTolerance,
    ),
    rule("电容", "耐压", &["Voltage Rating", "Rated Voltage"]),
    rule(
        "电容",
        "温度系数",
        &["Temperature Coefficient"],
    ),
    rule(
        "电容",
        "介质材料",
        &["Temperature Coefficient", "Dielectric Material"],
    ),
    rule("电容", "材质", &["Dielectric Material", "Temperature Coefficient"]),
    rule("电容", "容值", &["Capacitance", "Capacitance Value"]),
    // ── 电感 ──
    rule_t(
        "电感",
        "精度",
        &["Tolerance"],
        Transform::CleanTolerance,
    ),
    rule(
        "电感",
        "电阻",
        &["DC Resistance (DCR)", "Resistance", "DCR"],
    ),
    rule("电感", "直流电阻", &["DC Resistance (DCR)", "Resistance", "DCR"]),
    rule("电感", "DCR", &["DC Resistance (DCR)", "Resistance"]),
    rule(
        "电感",
        "饱和电流",
        &["Saturation Current (Isat)", "Saturation Current", "Isat"],
    ),
    rule(
        "电感",
        "温升电流",
        &["Rated Current", "Current Rating", "Temperature Rise Current"],
    ),
    rule("电感", "额定电流", &["Rated Current", "Current Rating"]),
    rule("电感", "感值", &["Inductance", "Inductance Value"]),
    // ── 二极管 ──
    rule(
        "二极管",
        "工作电流",
        &["Current - Rectified", "Current Rating", "Forward Current"],
    ),
    rule(
        "二极管",
        "反向电压",
        &[
            "Zener Voltage(Nom)",
            "Voltage - DC Reverse(Vr)",
            "Reverse Stand-Off Voltage (Vrwm)",
        ],
    ),
    rule(
        "二极管",
        "功率",
        &["Pd - Power Dissipation", "Power Dissipation"],
    ),
    rule(
        "二极管",
        "正向压降",
        &[
            "Voltage - Forward(Vf@If)",
            "Voltage - Forward (Vf)",
            "Forward Voltage (Vf)",
        ],
    ),
    rule("二极管", "漏电流", &["Reverse Leakage Current (Ir)"]),
    rule("二极管", "反向恢复时间", &["Reverse Recovery Time (trr)"]),
    rule(
        "二极管",
        "击穿电压",
        &["Voltage - Breakdown", "Zener Voltage(Range)"],
    ),
    // ── 三极管 ──
    rule("三极管", "Ic", &["Current - Collector(Ic)"]),
    rule("三极管", "集电极电流", &["Current - Collector(Ic)"]),
    rule(
        "三极管",
        "Vceo",
        &["Collector - Emitter Voltage VCEO"],
    ),
    rule("三极管", "Pc", &["Pd - Power Dissipation"]),
    rule("三极管", "功率", &["Pd - Power Dissipation"]),
    rule("三极管", "hfe", &["DC Current Gain"]),
    rule("三极管", "直流电流增益", &["DC Current Gain"]),
    rule(
        "三极管",
        "工作频率",
        &["Transition frequency(fT)", "Transition Frequency"],
    ),
    rule("三极管", "Icbo", &["Current - Collector Cutoff"]),
    rule("三极管", "Vce(sat)", &["Vce Saturation(VCE(sat))"]),
    rule("三极管", "Vebo", &["Emitter-Base Voltage(Vebo)"]),
    rule("三极管", "类型", &["type", "Type", "Number"]),
    rule("三极管", "极性", &["type", "Type", "Number"]),
    // ── 场效应管 ──
    rule("场效应管", "Vds", &["Drain to Source Voltage"]),
    rule("场效应管", "漏源电压", &["Drain to Source Voltage"]),
    rule(
        "场效应管",
        "Ids",
        &["Current - Continuous Drain(Id)"],
    ),
    rule(
        "场效应管",
        "漏极电流",
        &["Current - Continuous Drain(Id)"],
    ),
    rule("场效应管", "Rds", &["RDS(on)"]),
    rule("场效应管", "导通电阻", &["RDS(on)"]),
    rule("场效应管", "Pd", &["Pd - Power Dissipation"]),
    rule("场效应管", "功率", &["Pd - Power Dissipation"]),
    rule(
        "场效应管",
        "Vgsth",
        &["Gate Threshold Voltage (Vgs(th))"],
    ),
    rule(
        "场效应管",
        "栅极阈值电压",
        &["Gate Threshold Voltage (Vgs(th))"],
    ),
    rule("场效应管", "Qg", &["Gate Charge(Qg)"]),
    rule("场效应管", "栅极电荷", &["Gate Charge(Qg)"]),
    rule("场效应管", "Ciss", &["Input Capacitance(Ciss)"]),
    rule("场效应管", "输入电容", &["Input Capacitance(Ciss)"]),
    rule(
        "场效应管",
        "Crss",
        &["Reverse Transfer Capacitance (Crss@Vds)"],
    ),
    rule(
        "场效应管",
        "Coss",
        &["Output Capacitance(Coss)"],
    ),
    rule("场效应管", "Vgs", &["Vgs"]),
    rule("场效应管", "类型", &["Type", "Number"]),
    rule("场效应管", "极性", &["Type", "Number"]),
    // ── 电压保护 ──
    rule(
        "电压保护",
        "Vrwm@Ir",
        &["Reverse Stand-Off Voltage (Vrwm)"],
    ),
    rule(
        "电压保护",
        "Vrwm",
        &["Reverse Stand-Off Voltage (Vrwm)"],
    ),
    rule(
        "电压保护",
        "Ir",
        &["Reverse Leakage Current (Ir)"],
    ),
    rule(
        "电压保护",
        "Vbr@1mA",
        &["Voltage - Breakdown"],
    ),
    rule("电压保护", "Vbr", &["Voltage - Breakdown"]),
    rule("电压保护", "Vpp", &["Clamping Voltage"]),
    rule("电压保护", "钳位电压", &["Clamping Voltage"]),
    rule(
        "电压保护",
        "功率",
        &["Peak Pulse Power Dissipation (Ppp)"],
    ),
    rule(
        "电压保护",
        "峰值脉冲电流",
        &["Peak Pulse Current (Ipp)"],
    ),
    rule("电压保护", "极性", &["Polarity"]),
    // ── 连接器 ──
    rule_t(
        "连接器",
        "PIN数",
        &["Number of Pins", "Number of Contacts", "Pin Structure"],
        Transform::PinCount,
    ),
    rule_t(
        "连接器",
        "引脚数",
        &["Number of Pins", "Number of Contacts", "Pin Structure"],
        Transform::PinCount,
    ),
    rule_t(
        "连接器",
        "排数",
        &["Number of Rows"],
        Transform::ConnectorRows,
    ),
    rule("连接器", "间距", &["Pitch"]),
    rule("连接器", "行距", &["Row Spacing"]),
    rule("连接器", "高度", &["Insulation Height"]),
    rule(
        "连接器",
        "电流",
        &["Current Rating", "Current Rating-Power"],
    ),
    rule(
        "连接器",
        "额定电流",
        &["Current Rating", "Current Rating-Power"],
    ),
    rule("连接器", "电压", &["Voltage Rating (Max)", "Voltage Rating"]),
    rule("连接器", "额定电压", &["Voltage Rating (Max)", "Voltage Rating"]),
    // ── 开关 ──
    rule("开关", "电路结构", &["Circuit"]),
    rule("开关", "触点形式", &["Circuit"]),
    rule("开关", "额定电流", &["Current Rating"]),
    rule("开关", "电流", &["Current Rating"]),
    rule("开关", "额定电压", &["Voltage Rating"]),
    rule("开关", "电压", &["Voltage Rating"]),
    rule("开关", "接触电阻", &["Contact Resistance"]),
    rule("开关", "行程", &["Travel"]),
    // ── 光电器件 / 发光器件 ──
    rule("光电器件", "波长", &["Wavelength", "Peak Wavelength"]),
    rule("光电器件", "颜色", &["Color", "Emitting Color"]),
    rule("光电器件", "发光颜色", &["Color", "Emitting Color"]),
    rule(
        "光电器件",
        "正向电压",
        &["Forward Voltage (Vf)", "Voltage - Forward (Vf)"],
    ),
    rule("光电器件", "正向压降", &["Forward Voltage (Vf)"]),
    rule("光电器件", "正向电流", &["Forward Current"]),
    rule("光电器件", "功率", &["Pd - Power Dissipation"]),
    rule("光电器件", "发光强度", &["Luminous Intensity"]),
    rule("光电器件", "视角", &["Viewing Angle"]),
    rule("发光器件", "波长", &["Wavelength", "Peak Wavelength"]),
    rule("发光器件", "颜色", &["Color", "Emitting Color"]),
    rule("发光器件", "发光颜色", &["Color", "Emitting Color"]),
    rule(
        "发光器件",
        "正向电压",
        &["Forward Voltage (Vf)", "Voltage - Forward (Vf)"],
    ),
    rule("发光器件", "正向压降", &["Forward Voltage (Vf)"]),
    rule("发光器件", "正向电流", &["Forward Current"]),
    rule("发光器件", "功率", &["Pd - Power Dissipation"]),
    rule("发光器件", "发光强度", &["Luminous Intensity"]),
    rule("发光器件", "亮度", &["Luminous Intensity", "Brightness"]),
    rule("发光器件", "视角", &["Viewing Angle"]),
    // ── 光耦 ──
    rule(
        "光耦",
        "隔离电压",
        &["Isolation Voltage", "Voltage - Isolation"],
    ),
    rule(
        "光耦",
        "电流传输比",
        &["Current Transfer Ratio (CTR)", "CTR"],
    ),
    rule("光耦", "CTR", &["Current Transfer Ratio (CTR)", "CTR"]),
    rule("光耦", "正向电压", &["Forward Voltage (Vf)"]),
    rule("光耦", "正向电流", &["Forward Current"]),
    rule("光耦", "输出电压", &["Output Voltage"]),
    rule("光耦", "输出电流", &["Output Current"]),
    rule("光耦", "响应时间", &["Response Time"]),
    // ── 变压器 ──
    rule("变压器", "匝数比", &["Turns Ratio"]),
    rule("变压器", "电感量", &["Inductance"]),
    rule("变压器", "电感", &["Inductance"]),
    rule("变压器", "额定电流", &["Current Rating"]),
    rule("变压器", "电流", &["Current Rating"]),
    rule("变压器", "额定电压", &["Voltage Rating"]),
    rule("变压器", "电压", &["Voltage Rating"]),
    rule("变压器", "频率范围", &["Frequency Range"]),
    rule("变压器", "频率", &["Frequency Range", "Frequency"]),
    rule("变压器", "隔离电压", &["Isolation Voltage"]),
    // ── 滤波器 ──
    rule("滤波器", "频率", &["Frequency", "Center Frequency"]),
    rule("滤波器", "中心频率", &["Center Frequency", "Frequency"]),
    rule("滤波器", "阻抗", &["Impedance"]),
    rule("滤波器", "额定电流", &["Current Rating"]),
    rule("滤波器", "电流", &["Current Rating"]),
    rule("滤波器", "额定电压", &["Voltage Rating"]),
    rule("滤波器", "电压", &["Voltage Rating"]),
    rule("滤波器", "插入损耗", &["Insertion Loss"]),
    // ── 电流保护 ──
    rule("电流保护", "额定电流", &["Current Rating"]),
    rule("电流保护", "电流", &["Current Rating"]),
    rule("电流保护", "额定电压", &["Voltage Rating"]),
    rule("电流保护", "电压", &["Voltage Rating"]),
    rule("电流保护", "分断能力", &["Breaking Capacity"]),
    rule("电流保护", "电阻", &["Resistance", "DC Resistance"]),
    rule("电流保护", "内阻", &["Resistance", "DC Resistance"]),
    // ── 显示屏 ──
    rule("显示屏", "分辨率", &["Resolution"]),
    rule("显示屏", "接口", &["Interface"]),
    rule("显示屏", "接口类型", &["Interface"]),
    rule("显示屏", "工作电压", &["Supply Voltage", "Voltage - Supply"]),
    rule("显示屏", "供电电压", &["Supply Voltage", "Voltage - Supply"]),
    rule("显示屏", "亮度", &["Brightness"]),
    rule("显示屏", "尺寸", &["Size", "Diagonal Size"]),
    rule("显示屏", "屏幕尺寸", &["Size", "Diagonal Size"]),
    // ── 机电 ──
    rule("机电", "额定电压", &["Voltage Rating"]),
    rule("机电", "电压", &["Voltage Rating"]),
    rule("机电", "额定电流", &["Current Rating"]),
    rule("机电", "电流", &["Current Rating"]),
    rule("机电", "转速", &["Speed", "Rated Speed"]),
    rule("机电", "尺寸", &["Size"]),
    rule("机电", "外形尺寸", &["Size"]),
    // ── 模块 ──
    rule("模块", "输入电压", &["Voltage - Supply"]),
    rule("模块", "工作电压", &["Voltage - Supply"]),
    rule("模块", "输出电压", &["Output Voltage"]),
    rule("模块", "输出电流", &["Output Current", "Output Current(Max)"]),
    rule("模块", "输出功率", &["Output Power"]),
    rule("模块", "功率", &["Output Power"]),
    rule("模块", "隔离电压", &["Isolation Voltage(Vrms)", "Isolation Voltage"]),
    rule("模块", "转换效率", &["Conversion Efficiency"]),
    rule("模块", "输出路数", &["Number of Outputs"]),
    rule("模块", "长度", &["Length"]),
    rule("模块", "宽度", &["Width"]),
    rule("模块", "高度", &["Height"]),
    // ── 电声 ──
    rule("电声", "额定电压", &["Voltage Rating"]),
    rule("电声", "工作电压", &["Voltage Rating"]),
    rule("电声", "额定电流", &["Current Rating"]),
    rule("电声", "电流", &["Current Rating"]),
    rule("电声", "频率", &["Frequency", "Resonant Frequency"]),
    rule("电声", "谐振频率", &["Resonant Frequency", "Frequency"]),
    rule("电声", "声压级", &["Sound Pressure Level", "SPL"]),
    rule("电声", "声压", &["Sound Pressure Level", "SPL"]),
    rule("电声", "尺寸", &["Size"]),
    rule("电声", "直径", &["Diameter"]),
    // ── 频率控制 ──
    rule(
        "频率控制",
        "频率",
        &["Frequency", "Nominal Frequency"],
    ),
    rule("频率控制", "标称频率", &["Frequency", "Nominal Frequency"]),
    rule("频率控制", "负载电容", &["Load Capacitance"]),
    rule(
        "频率控制",
        "频率稳定度",
        &["Frequency Stability"],
    ),
    rule(
        "频率控制",
        "频差",
        &["Frequency Tolerance", "Frequency Stability"],
    ),
    rule(
        "频率控制",
        "频率公差",
        &["Frequency Tolerance", "Frequency Stability"],
    ),
    rule_t(
        "频率控制",
        "精度",
        &["Frequency Tolerance", "Frequency Stability"],
        Transform::CleanTolerance,
    ),
    rule("频率控制", "ESR", &["ESR", "Equivalent Series Resistance"]),
    rule(
        "频率控制",
        "等效串联电阻",
        &["ESR", "Equivalent Series Resistance"],
    ),
    // ── 五金 / 配件（仅映射明确存在的结构尺寸列） ──
    rule("五金", "尺寸", &["Size", "Dimensions"]),
    rule("五金", "长度", &["Length"]),
    rule("五金", "宽度", &["Width"]),
    rule("五金", "高度", &["Height"]),
    rule("五金", "厚度", &["Thickness"]),
    rule("五金", "材质", &["Material"]),
    rule("配件", "尺寸", &["Size", "Dimensions"]),
    rule("配件", "规格", &["Specification", "Size"]),
    rule("配件", "长度", &["Length"]),
    rule("配件", "宽度", &["Width"]),
    rule("配件", "材质", &["Material"]),
    // ── 线材 ──
    rule("线材", "额定电压", &["Voltage Rating"]),
    rule("线材", "电压", &["Voltage Rating"]),
    rule("线材", "额定电流", &["Current Rating"]),
    rule("线材", "电流", &["Current Rating"]),
    rule("线材", "长度", &["Length"]),
    rule("线材", "线规", &["AWG", "Wire Gauge"]),
    rule("线材", "AWG", &["AWG", "Wire Gauge"]),
    rule("线材", "芯数", &["Number of Conductors"]),
];

pub fn apply_transform(transform: Transform, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let value = match transform {
        Transform::Raw => trimmed.to_string(),
        Transform::CleanTolerance => trimmed
            .trim_start_matches("±")
            .trim_start_matches("+/-")
            .trim()
            .to_string(),
        Transform::PinCount => {
            let lower = trimmed.to_ascii_lowercase();
            if let Some((_, tail)) = lower.split_once('x') {
                let digits: String = tail
                    .trim()
                    .chars()
                    .take_while(|ch| ch.is_ascii_digit())
                    .collect();
                if !digits.is_empty() {
                    digits
                } else {
                    trimmed.trim_end_matches(['P', 'p']).to_string()
                }
            } else {
                trimmed.trim_end_matches(['P', 'p']).to_string()
            }
        }
        Transform::ConnectorRows => {
            if trimmed.contains("单排") || trimmed.starts_with("1x") {
                "1".to_string()
            } else if trimmed.contains("双排") || trimmed.starts_with("2x") {
                "2".to_string()
            } else if trimmed.contains("三排") || trimmed.starts_with("3x") {
                "3".to_string()
            } else if trimmed.contains("四排") || trimmed.starts_with("4x") {
                "4".to_string()
            } else {
                trimmed.to_string()
            }
        }
    };
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_all_24_category_tables() {
        let tables = [
            "ic", "三极管", "二极管", "五金", "光电器件", "光耦", "发光器件", "变压器",
            "场效应管", "开关", "显示屏", "机电", "模块", "滤波器", "电压保护", "电声",
            "电容", "电感", "电流保护", "电阻", "线材", "连接器", "配件", "频率控制",
        ];
        for table in tables {
            let has_table_rule = PARAMETER_RULES
                .iter()
                .any(|rule| rule.table.eq_ignore_ascii_case(table));
            assert!(
                has_table_rule,
                "expected at least one parameter mapping for table {table}"
            );
        }
        assert!(!CATALOG_VERSION.is_empty());
    }

    #[test]
    fn transforms_only_clear_unit_shapes() {
        assert_eq!(
            apply_transform(Transform::CleanTolerance, "±1%").as_deref(),
            Some("1%")
        );
        assert_eq!(
            apply_transform(Transform::CleanTolerance, "±100ppm/℃").as_deref(),
            Some("100ppm/℃")
        );
        assert_eq!(
            apply_transform(Transform::PinCount, "4P").as_deref(),
            Some("4")
        );
        assert_eq!(
            apply_transform(Transform::PinCount, "1x4P").as_deref(),
            Some("4")
        );
        assert_eq!(
            apply_transform(Transform::ConnectorRows, "单排").as_deref(),
            Some("1")
        );
        assert_eq!(
            apply_transform(Transform::ConnectorRows, "双排").as_deref(),
            Some("2")
        );
        assert_eq!(apply_transform(Transform::Raw, "  "), None);
    }
}
