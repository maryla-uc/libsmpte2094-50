/*
 * Copyright 2026 Google LLC
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
// Basic types, according to SMPTE ST 2094-50.
// Serialization and deserialization functions are also provided.
use crate::pchip::pchip_slopes;
use std::f32::consts::PI;

const NUM_MIX_PARAMS: usize = 6;
const MIX_PARAM_SCALE: f32 = 50000.0;
const CHROMATICITY_SCALE: f32 = 50000.0;
const HDR_REFERENCE_WHITE_SCALE: f32 = 5.0;
const MIN_ENCODED_HDR_REFERENCE_WHITE: f32 = 1.0;
const MAX_ENCODED_HDR_REFERENCE_WHITE: f32 = MAX_HDR_REFERENCE_WHITE * HDR_REFERENCE_WHITE_SCALE;
const HDR_HEADROOM_SCALE: f32 = 10000.0;
const MAX_ENCODED_HDR_HEADROOM: i32 = (MAX_HDR_HEADROOM_LOG2 * HDR_HEADROOM_SCALE) as i32;
const CONTROL_POINT_X_SCALE: f32 = 1000.0;
const MAX_ENCODED_CONTROL_POINT_X: i32 = (MAX_CONTROL_POINT_X * CONTROL_POINT_X_SCALE) as i32;
const CONTROL_POINT_Y_SCALE: f32 = 10000.0;
const MAX_ENCODED_CONTROL_POINT_Y: i32 = (MAX_CONTROL_POINT_Y * CONTROL_POINT_Y_SCALE) as i32;
const CONTROL_POINT_THETA_SCALE: f32 = 36000.0;
const MIN_ENCODED_CONTROL_POINT_THETA: i32 = 1;
const MAX_ENCODED_CONTROL_POINT_THETA: i32 = 35999;

/// Application version defined by SMPTE ST 2094-50, section 6.1.1.
pub const APPLICATION_VERSION: i32 = 0;
/// Minimum application version defined by SMPTE ST 2094-50, section 6.1.1.
pub const MINIMUM_APPLICATION_VERSION: i32 = 0;

/// Default mastering display HDR reference white in cd/m^2 (SMPTE ST 2094-50, section 6.1.2).
pub const DEFAULT_HDR_REFERENCE_WHITE: f32 = 203.0;
/// Maximum mastering display HDR reference white in cd/m^2 (SMPTE ST 2094-50, section 6.1.2).
pub const MAX_HDR_REFERENCE_WHITE: f32 = 10000.0;

/// Default baseline HDR headroom in log2 (SMPTE ST 2094-50, section 6.2.2).
pub const DEFAULT_BASELINE_HDR_HEADROOM_LOG2: f32 = 0.0;
/// Minimum HDR headroom in log2 (SMPTE ST 2094-50, section 6.2.2).
pub const MIN_HDR_HEADROOM_LOG2: f32 = 0.0;
/// Maximum HDR headroom in log2 (SMPTE ST 2094-50, section 6.2.2).
pub const MAX_HDR_HEADROOM_LOG2: f32 = 6.0;

/// Maximum number of control points in a tone mapping curve (SMPTE ST 2094-50, section 6.5.2).
pub const MAX_CURVE_SIZE: usize = 32;
/// Minimum control point x-coordinate (SMPTE ST 2094-50, section 6.5.2).
pub const MIN_CONTROL_POINT_X: f32 = 0.0;
/// Maximum control point x-coordinate (SMPTE ST 2094-50, section 6.5.2).
pub const MAX_CONTROL_POINT_X: f32 = 64.0;
/// Minimum control point y-coordinate (SMPTE ST 2094-50, section 6.5.2).
pub const MIN_CONTROL_POINT_Y: f32 = -6.0;
/// Maximum control point y-coordinate (SMPTE ST 2094-50, section 6.5.2).
pub const MAX_CONTROL_POINT_Y: f32 = 6.0;

/// Maximum number of alternative tone mapping rules (SMPTE ST 2094-50, section 6.2.2).
pub const MAX_RULES_SIZE: usize = 4;

/// Weight of each of the R, G and B channels for component mixing type 2 (the max weight is 0.5).
const MIX_TYPE_2_RGB_WEIGHT: f32 = (0.5 / 3.0) as f32;

/// Gain application space chromaticities `[xr, yr, xg, yg, xb, yb, xw, yw]` for Rec. 709 (sRGB)
/// (mode 0 in SMPTE ST 2094-50, section 6.2.2).
pub const CHROMATICITIES_SRGB: [f32; 8] = [0.64, 0.33, 0.3, 0.6, 0.15, 0.06, 0.3127, 0.329];
/// Gain application space chromaticities `[xr, yr, xg, yg, xb, yb, xw, yw]` for Display P3
/// (mode 1 in SMPTE ST 2094-50, section 6.2.2).
pub const CHROMATICITIES_DISPLAY_P3: [f32; 8] =
    [0.68, 0.32, 0.265, 0.69, 0.15, 0.06, 0.3127, 0.329];
/// Gain application space chromaticities `[xr, yr, xg, yg, xb, yb, xw, yw]` for Rec. 2020
/// (mode 2 in SMPTE ST 2094-50, section 6.2.2).
pub const CHROMATICITIES_REC2020: [f32; 8] =
    [0.708, 0.292, 0.17, 0.797, 0.131, 0.046, 0.3127, 0.329];

/// Canonical gain application space chromaticities `[xr, yr, xg, yg, xb, yb, xw, yw]` for
/// Rec. 709 (sRGB), Display P3, and Rec. 2020 (modes 0, 1, and 2 in SMPTE ST 2094-50).
pub const GAIN_APPLICATION_SPACE_CHROMATICITIES: [[f32; 8]; 3] =
    [CHROMATICITIES_SRGB, CHROMATICITIES_DISPLAY_P3, CHROMATICITIES_REC2020];

/// Returns the value that would be encoded for a given float value and scale.
fn encoded_float(value: f32, scale: f32) -> u16 {
    // Assumes that for negative values, the sign is encoded separately, and we only care about the
    // absolute value here.
    (value.abs() * scale).round() as u16
}

/// Returns the value that would be decoded from a given encoded float value and scale.
fn encode_decode_float(value: f32, scale: f32) -> f32 {
    encoded_float(value, scale) as f32 / scale * value.signum()
}

/// A 2D control point with an optional slope `m`, used to define tone mapping curves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct ControlPoint {
    /// The x-coordinate of the control point, in the range [0.0, 64.0].
    pub x: f32,
    /// The y-coordinate of the control point, in the range [-6.0, 6.0].
    pub y: f32,
    /// Optional slope (derivative) at this control point, used if `use_pchip_slope` is false.
    pub m: f32,
}

impl ControlPoint {
    /// Returns true if the point satisfies the validity constraints in SMPTE ST 2094-50, section
    /// 6.5.2.
    pub fn is_valid(&self) -> bool {
        // SMPTE ST 2094-50, section 6.5.2.
        (MIN_CONTROL_POINT_X..=MAX_CONTROL_POINT_X).contains(&self.x)
            && (MIN_CONTROL_POINT_Y..=MAX_CONTROL_POINT_Y).contains(&self.y)
    }
}

/// Component mixing parameters for tone mapping rules, defined according to SMPTE ST 2094-50.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct ComponentMix {
    /// Mixing weights for the respective R, G, and B color channels, each in [0.0, 1.0].
    pub rgb: [f32; 3],
    /// Mixing weight for the maximum color channel value (max(R, G, B)), in [0.0, 1.0].
    pub max: f32,
    /// Mixing weight for the minimum color channel value (min(R, G, B)), in [0.0, 1.0].
    pub min: f32,
    /// Mixing weight for the individual component channel, in [0.0, 1.0].
    pub component: f32,
}

impl ComponentMix {
    /// Returns true if the component mix satisfies the validity constraints in SMPTE ST 2094-50,
    /// section 6.4.2.
    pub fn is_valid(&self) -> bool {
        // SMPTE ST 2094-50, section 6.4.2.
        let all_in_range = self.rgb.iter().all(|&c| (0.0..=1.0).contains(&c))
            && (0.0..=1.0).contains(&self.max)
            && (0.0..=1.0).contains(&self.min)
            && (0.0..=1.0).contains(&self.component);
        let sum = self.rgb[0] + self.rgb[1] + self.rgb[2] + self.max + self.min + self.component;
        all_in_range && sum > 0.0
    }

    // Returns the mix encoding type, in {0..3}. Types 0 to 2 are only used if the mix is exactly
    // equal to the parameters they decode to; anything else is written explicitly as type 3.
    fn mix_type(&self) -> i32 {
        if self.rgb == [0.0, 0.0, 0.0]
            && self.max == 1.0
            && self.min == 0.0
            && self.component == 0.0
        {
            0
        } else if self.rgb == [0.0, 0.0, 0.0]
            && self.max == 0.0
            && self.min == 0.0
            && self.component == 1.0
        {
            1
        } else if self.rgb == [MIX_TYPE_2_RGB_WEIGHT; 3]
            && self.max == 0.5
            && self.min == 0.0
            && self.component == 0.0
        {
            2
        } else {
            3
        }
    }
}

/// Alternative tone mapping rule defining a curve, headroom, and mixing parameters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToneMappingRule {
    /// The log2 upper limit of the alternate display headroom, in the range [0.0, 6.0].
    pub alternate_hdr_headroom_log2: f32,
    /// The sequence of control points specifying the tone mapping curve (up to 32 points).
    pub curve: Vec<ControlPoint>,
    /// True if PCHIP slopes should be computed dynamically, false to use `m` from control points.
    pub use_pchip_slope: bool,
    /// The component mixing parameters for this tone mapping rule.
    pub mix: ComponentMix,
}

impl ToneMappingRule {
    /// Returns true if the tone mapping rule satisfies the validity constraints in SMPTE ST
    /// 2094-50.
    pub fn is_valid(&self) -> bool {
        // SMPTE ST 2094-50, section 6.2.2.
        if !(MIN_HDR_HEADROOM_LOG2..=MAX_HDR_HEADROOM_LOG2)
            .contains(&self.alternate_hdr_headroom_log2)
        {
            return false;
        }
        // SMPTE ST 2094-50, section 6.5.2.
        if self.curve.is_empty() || self.curve.len() > MAX_CURVE_SIZE {
            return false;
        }
        if !self.curve.iter().all(|p| p.is_valid() && (self.use_pchip_slope || p.m.is_finite())) {
            return false;
        }
        for i in 0..self.curve.len() - 1 {
            if self.curve[i].x > self.curve[i + 1].x {
                return false;
            }
            let encoded_x = encoded_float(self.curve[i].x, CONTROL_POINT_X_SCALE);
            let encoded_x_next = encoded_float(self.curve[i + 1].x, CONTROL_POINT_X_SCALE);
            let encoded_y = (self.curve[i].y * CONTROL_POINT_Y_SCALE).round() as i32;
            let encoded_y_next = (self.curve[i + 1].y * CONTROL_POINT_Y_SCALE).round() as i32;
            if encoded_x == encoded_x_next && encoded_y != encoded_y_next {
                return false;
            }
        }
        self.mix.is_valid()
    }

    /// Returns a reference to the control points defining the curve.
    pub fn get_curve(&self) -> &[ControlPoint] {
        &self.curve
    }
    /// Adds a control point to the curve.
    pub fn add_point(&mut self, point: ControlPoint) {
        self.curve.push(point);
    }
}

/// SMPTE ST 2094-50 dynamic metadata container, holding global parameters and tone mapping rules.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DynamicMetadata {
    /// True if adaptive tone mapping metadata is present.
    pub has_adaptive_tone_map_flag: bool,
    /// True if Reference White Tone Mapping (RWTM) is used to populate the rules.
    pub use_reference_white_tone_mapping_flag: bool,
    /// The mastering display HDR reference white in nits, in the range (0.0, 10000.0].
    pub hdr_reference_white: f32,
    /// The log2 upper limit of the baseline mastering display headroom, in the range [0.0, 6.0].
    pub baseline_hdr_headroom_log2: f32,
    /// Primaries and white point chromaticities of the color space where gain is applied.
    pub gain_application_space_chromaticities: [f32; 8],
    /// The sequence of alternative tone mapping rules (at most 4 elements).
    pub rules: Vec<ToneMappingRule>,
}

/// Result of a SMPTE ST 2094-50 serialization for C++ wrapping, containing the serialized bytes or
/// an error message.
pub struct ToSt209450Result {
    /// True if the serialization was successful, false otherwise.
    pub success: bool,
    /// The serialized SMPTE ST 2094-50 binary data buffer.
    pub data: Vec<u8>,
    /// Detailed error message if serialization failed.
    pub error_message: String,
}

impl ToSt209450Result {
    /// Returns the serialized data buffer if successful.
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }
    /// Returns the error message if serialization failed.
    pub fn get_error_message(&self) -> &str {
        &self.error_message
    }
}

/// Foreign function interface wrapper for `DynamicMetadata::to_st2094_50`.
pub fn to_st209450_ffi(metadata: &DynamicMetadata) -> ToSt209450Result {
    match metadata.to_st2094_50() {
        Ok(data) => ToSt209450Result { success: true, data, error_message: String::new() },
        Err(e) => ToSt209450Result { success: false, data: Vec::new(), error_message: e },
    }
}

/// Foreign function interface wrapper for `DynamicMetadata::is_valid`.
pub fn is_valid_ffi(metadata: &DynamicMetadata) -> bool {
    metadata.is_valid()
}

/// Result of a SMPTE ST 2094-50 deserialization for C++ wrapping, containing the parsed metadata or
/// an error message.
#[repr(C)]
pub struct FromSt209450Result {
    /// True if deserialization was successful, false otherwise.
    pub success: bool,
    /// The deserialized dynamic metadata container.
    pub metadata: DynamicMetadata,
    /// Detailed error message if deserialization failed.
    pub error_message: String,
}

impl FromSt209450Result {
    /// Returns the error message if deserialization failed.
    pub fn get_error_message(&self) -> &str {
        &self.error_message
    }
}

/// Foreign function interface wrapper for `DynamicMetadata::from_st2094_50`.
pub fn from_st209450_ffi(data: &[u8]) -> FromSt209450Result {
    match DynamicMetadata::from_st2094_50(data) {
        Ok(metadata) => {
            FromSt209450Result { success: true, metadata, error_message: String::new() }
        }
        Err(e) => FromSt209450Result {
            success: false,
            metadata: DynamicMetadata::default(),
            error_message: e,
        },
    }
}

/// A generic result structure for C++ wrapping representing success or failure with an error
/// message.
pub struct SimpleResult {
    /// True if the operation was successful, false otherwise.
    pub success: bool,
    /// Detailed error message if the operation failed.
    pub error_message: String,
}

impl SimpleResult {
    /// Returns the error message if the operation failed.
    pub fn get_error_message(&self) -> &str {
        &self.error_message
    }
}

/// Converts a Rust `Result<(), String>` into a `SimpleResult` for FFI returns.
pub fn to_simple_result(result: Result<(), String>) -> SimpleResult {
    match result {
        Ok(_) => SimpleResult { success: true, error_message: String::new() },
        Err(e) => SimpleResult { success: false, error_message: e },
    }
}

/// Foreign function interface wrapper for `DynamicMetadata::populate_implicit_parameters`.
pub fn populate_implicit_parameters_ffi(metadata: &mut DynamicMetadata) -> SimpleResult {
    to_simple_result(metadata.populate_implicit_parameters())
}

/// Foreign function interface wrapper for `DynamicMetadata::populate_pchip_slopes`.
pub fn dynamic_metadata_populate_pchip_slopes_ffi(metadata: &mut DynamicMetadata) -> SimpleResult {
    to_simple_result(metadata.populate_pchip_slopes())
}

impl DynamicMetadata {
    /// Returns true if the metadata satisfies all mandatory parameter constraints in SMPTE ST
    /// 2094-50, including constraints required for serialization.
    pub fn is_valid(&self) -> bool {
        // SMPTE ST 2094-50, section 6.1.2.
        if !(self.hdr_reference_white > 0.0 && self.hdr_reference_white <= MAX_HDR_REFERENCE_WHITE)
        {
            return false;
        }
        let encoded_hdr_reference_white =
            encoded_float(self.hdr_reference_white, HDR_REFERENCE_WHITE_SCALE);
        if encoded_hdr_reference_white == 0 {
            return false;
        }
        if !self.has_adaptive_tone_map_flag {
            return true;
        }
        // SMPTE ST 2094-50, section 6.2.2.
        if !(MIN_HDR_HEADROOM_LOG2..=MAX_HDR_HEADROOM_LOG2)
            .contains(&self.baseline_hdr_headroom_log2)
        {
            return false;
        }
        let encoded_baseline = encoded_float(self.baseline_hdr_headroom_log2, HDR_HEADROOM_SCALE);
        if self.rules.len() > MAX_RULES_SIZE {
            return false;
        }
        for i in 0..self.rules.len() {
            let encoded_alt =
                encoded_float(self.rules[i].alternate_hdr_headroom_log2, HDR_HEADROOM_SCALE);
            if encoded_alt == encoded_baseline {
                return false;
            }
            if i > 0 {
                let alt_prev = self.rules[i - 1].alternate_hdr_headroom_log2;
                let encoded_alt_prev = encoded_float(alt_prev, HDR_HEADROOM_SCALE);
                if encoded_alt_prev >= encoded_alt {
                    return false;
                }
            }
        }
        if self.gain_application_space_chromaticities.iter().any(|&c| !(0.0..=1.0).contains(&c)) {
            return false;
        }

        // SMPTE ST 2094-50, section 6.2.2.
        // Check triangle area and interior point.
        let c = self
            .gain_application_space_chromaticities
            .map(|c| encode_decode_float(c, CHROMATICITY_SCALE));
        let (xr, yr) = (c[0], c[1]);
        let (xg, yg) = (c[2], c[3]);
        let (xb, yb) = (c[4], c[5]);
        let (xw, yw) = (c[6], c[7]);

        let area = 0.5 * (xr * (yg - yb) + xg * (yb - yr) + xb * (yr - yg)).abs();
        if area == 0.0 {
            return false;
        }
        // Barycentric coordinates for white point
        let det = (yg - yb) * (xr - xb) + (xb - xg) * (yr - yb);
        let l1 = ((yg - yb) * (xw - xb) + (xb - xg) * (yw - yb)) / det;
        let l2 = ((yb - yr) * (xw - xb) + (xr - xb) * (yw - yb)) / det;
        let l3 = 1.0 - l1 - l2;
        // Check that the white point is inside or very close to the boundary of
        // the RGB triangle.
        if !(l1 > 0.0 && l2 > 0.0 && l3 > 0.0) {
            return false;
        }

        for rule in &self.rules {
            if !rule.is_valid() {
                return false;
            }

            // SMPTE ST 2094-50, section 6.2.3.
            // Check the sign of y values.
            // This constraint is a "should" in the spec but is mandatory for serialization.
            let h_alt = rule.alternate_hdr_headroom_log2;
            let h_baseline = self.baseline_hdr_headroom_log2;
            for pt in &rule.curve {
                if h_alt > h_baseline && pt.y < 0.0 {
                    return false;
                }
                if h_alt < h_baseline && pt.y > 0.0 {
                    return false;
                }
            }
        }
        true
    }

    /// Returns the index mode for the gain application space chromaticities, or 3 if custom.
    fn gain_application_space_chromaticities_mode(&self) -> i32 {
        GAIN_APPLICATION_SPACE_CHROMATICITIES
            .iter()
            .position(|&chromaticities| {
                self.gain_application_space_chromaticities == chromaticities
            })
            .unwrap_or(3) as i32
    }

    /// Returns a reference to the tone mapping rules.
    pub fn get_rules(&self) -> &[ToneMappingRule] {
        &self.rules
    }

    /// Adds a tone mapping rule to the metadata.
    pub fn add_rule(&mut self, rule: ToneMappingRule) {
        self.rules.push(rule);
    }

    /// Implements section C.3.8 of SMPTE ST 2094-50, populating rules using Reference White Tone
    /// Mapping (RWTM).
    fn populate_using_rwtm(&mut self) {
        self.has_adaptive_tone_map_flag = true;
        self.use_reference_white_tone_mapping_flag = true;
        self.gain_application_space_chromaticities = CHROMATICITIES_REC2020;

        if self.baseline_hdr_headroom_log2 == 0.0 {
            self.rules.clear();
            return;
        }

        // Set the two alternate image headrooms using Formula (C.1).
        self.rules.resize(2, ToneMappingRule::default());
        self.rules[0].alternate_hdr_headroom_log2 = 0.0;
        self.rules[1].alternate_hdr_headroom_log2 = (8.0f32 / 3.0f32).log2()
            * (self.baseline_hdr_headroom_log2 / (1000.0f32 / DEFAULT_HDR_REFERENCE_WHITE).log2())
                .min(1.0);

        for (a, rule) in self.rules.iter_mut().enumerate() {
            // Use maxRGB for applying the curve.
            rule.mix.max = 1.0;
            rule.mix.rgb = [0.0; 3];
            rule.mix.min = 0.0;
            rule.mix.component = 0.0;

            // Compute y_white from Formula (C.2).
            let y_white = if a == 1 {
                1.0
            } else {
                1.0 - 0.5
                    * (self.baseline_hdr_headroom_log2
                        / (1000.0f32 / DEFAULT_HDR_REFERENCE_WHITE).log2())
                    .min(1.0)
            };

            // Compute the Bezier control points using Formula (C.3).
            let kappa = 0.65;
            let x_knee = 1.0;
            let y_knee = y_white;
            let x_max = self.baseline_hdr_headroom_log2.exp2();
            let y_max = rule.alternate_hdr_headroom_log2.exp2();
            let x_mid = (1.0 - kappa) * x_knee + kappa * (x_knee * y_max / y_knee);
            let y_mid = (1.0 - kappa) * y_knee + kappa * y_max;

            // Compute the quadratic coefficients using Formula (C.5).
            let a_x = x_knee - 2.0 * x_mid + x_max;
            let a_y = y_knee - 2.0 * y_mid + y_max;
            let b_x = 2.0 * x_mid - 2.0 * x_knee;
            let b_y = 2.0 * y_mid - 2.0 * y_knee;
            let c_x = x_knee;
            let c_y = y_knee;

            rule.curve.resize(8, ControlPoint::default());
            rule.use_pchip_slope = false;
            for c in 0..8 {
                // Compute the linear domain curve values using Formula (C.4).
                let t = c as f32 / 7.0;
                let x = a_x * t * t + b_x * t + c_x;
                let y = a_y * t * t + b_y * t + c_y;
                let m = (2.0 * a_y * t + b_y) / (2.0 * a_x * t + b_x);

                // Compute the log domain curve values using Formula (C.6).
                rule.curve[c].x = x;
                rule.curve[c].y = (y / x).log2();
                rule.curve[c].m = (x * m - y) / (x * y * 2.0f32.ln());
            }
        }
    }

    /// Populates the PCHIP slopes for each rule in the metadata.
    ///
    /// For those rules, the existing slope values, if any, are overwritten
    /// and the `use_pchip_slope` flag is set to `false`.
    pub fn populate_pchip_slopes(&mut self) -> Result<(), String> {
        for rule in &mut self.rules {
            if rule.curve.is_empty() || !rule.use_pchip_slope {
                continue;
            }
            let x: Vec<f32> = rule.curve.iter().map(|pt| pt.x).collect();
            let y: Vec<f32> = rule.curve.iter().map(|pt| pt.y).collect();
            let slopes = pchip_slopes(&x, &y)?;
            if slopes.len() != rule.curve.len() {
                return Err(format!(
                    "Number of PCHIP slopes {} does not match number of control points {}",
                    slopes.len(),
                    rule.curve.len()
                ));
            }
            for (i, slope) in slopes.iter().enumerate() {
                rule.curve[i].m = *slope;
            }
            rule.use_pchip_slope = false;
        }
        Ok(())
    }

    /// Populates implicit parameters in the metadata, such as RWTM rules and PCHIP slopes.
    pub fn populate_implicit_parameters(&mut self) -> Result<(), String> {
        if self.use_reference_white_tone_mapping_flag {
            self.populate_using_rwtm();
        }
        self.populate_pchip_slopes()
    }

    /// Serializes the dynamic metadata to the SMPTE ST 2094-50 binary format.
    fn to_st2094_50(&self) -> Result<Vec<u8>, String> {
        let mut writer = BitWriter::new();

        // smpte_st_2094_50_application_info()
        writer.write(APPLICATION_VERSION as u16, 3);
        writer.write(MINIMUM_APPLICATION_VERSION as u16, 3);
        writer.write(0, 2); // reserved

        // smpte_st_2094_50_color_volume_transform()
        writer.write_bit(self.hdr_reference_white != DEFAULT_HDR_REFERENCE_WHITE);
        writer.write_bit(self.has_adaptive_tone_map_flag);
        writer.write(0, 6); // reserved

        if self.hdr_reference_white != DEFAULT_HDR_REFERENCE_WHITE {
            if !(self.hdr_reference_white > 0.0
                && self.hdr_reference_white <= MAX_HDR_REFERENCE_WHITE)
            {
                return Err(format!(
                    "hdr_reference_white: {} is out of range (0, {}]",
                    self.hdr_reference_white, MAX_HDR_REFERENCE_WHITE
                ));
            }
            if encoded_float(self.hdr_reference_white, HDR_REFERENCE_WHITE_SCALE) == 0 {
                return Err(format!(
                    "hdr_reference_white: {} rounds to 0 when encoded",
                    self.hdr_reference_white
                ));
            }
            writer.write_float(self.hdr_reference_white * HDR_REFERENCE_WHITE_SCALE);
        }

        if !self.has_adaptive_tone_map_flag {
            return Ok(writer.get_data());
        }

        // smpte_st_2094_50_adaptive_tone_map()

        // baseline_hdr_headroom
        if !(MIN_HDR_HEADROOM_LOG2..=MAX_HDR_HEADROOM_LOG2)
            .contains(&self.baseline_hdr_headroom_log2)
        {
            return Err(format!(
                "baseline_hdr_headroom_log2: {} is out of range [{}, {}]",
                self.baseline_hdr_headroom_log2, MIN_HDR_HEADROOM_LOG2, MAX_HDR_HEADROOM_LOG2
            ));
        }
        let encoded_baseline = encoded_float(self.baseline_hdr_headroom_log2, HDR_HEADROOM_SCALE);
        writer.write_float(self.baseline_hdr_headroom_log2 * HDR_HEADROOM_SCALE);
        // use_reference_white_tone_mapping_flag
        writer.write_bit(self.use_reference_white_tone_mapping_flag);
        if self.use_reference_white_tone_mapping_flag {
            writer.write(0, 7); // reserved
            return Ok(writer.get_data());
        }

        // num_alternate_images
        if self.rules.len() > MAX_RULES_SIZE {
            return Err(format!(
                "num_alternate_images: {} is out of range [0, {}]",
                self.rules.len(),
                MAX_RULES_SIZE
            ));
        }
        writer.write(self.rules.len() as u16, 3);
        // gain_application_space_chromaticities_flag
        let mode = self.gain_application_space_chromaticities_mode();
        writer.write(mode as u16, 2);

        // has_common_mix_params_flag
        let has_common_mix_params_flag =
            self.rules.iter().skip(1).all(|rule| rule.mix == self.rules[0].mix);
        writer.write_bit(has_common_mix_params_flag);

        // has_common_curve_params_flag
        let mut has_common_curve_params_flag = true;
        for rule in self.rules.iter().skip(1) {
            has_common_curve_params_flag &= rule.use_pchip_slope == self.rules[0].use_pchip_slope
                && rule.curve.len() == self.rules[0].curve.len();
            for i in 0..rule.curve.len() {
                if has_common_curve_params_flag {
                    has_common_curve_params_flag &= rule.curve[i].x == self.rules[0].curve[i].x;
                }
            }
        }
        writer.write_bit(has_common_curve_params_flag);

        if mode == 3 {
            for r in self.gain_application_space_chromaticities {
                if !(0.0..=1.0).contains(&r) {
                    return Err(format!(
                        "gain_application_space_chromaticities: {} is out of range [0, 1]",
                        r
                    ));
                }
                writer.write_float(r * CHROMATICITY_SCALE);
            }
        }

        let mut prev_encoded_alt: Option<u16> = None;
        for (a, rule) in self.rules.iter().enumerate() {
            // alternate_hdr_headrooms[a]
            if !(MIN_HDR_HEADROOM_LOG2..=MAX_HDR_HEADROOM_LOG2)
                .contains(&rule.alternate_hdr_headroom_log2)
            {
                return Err(format!(
                    "alternate_hdr_headroom_log2: {} is out of range [{}, {}] for alternate image {}",
                    rule.alternate_hdr_headroom_log2,
                    MIN_HDR_HEADROOM_LOG2,
                    MAX_HDR_HEADROOM_LOG2,
                    a
                ));
            }
            let encoded_alt = encoded_float(rule.alternate_hdr_headroom_log2, HDR_HEADROOM_SCALE);
            if encoded_alt == encoded_baseline {
                return Err(format!(
                    "alternate_hdr_headroom_log2: {} equals baseline_hdr_headroom_log2: {} for alternate image {}",
                    rule.alternate_hdr_headroom_log2, self.baseline_hdr_headroom_log2, a
                ));
            }
            if let Some(prev) = prev_encoded_alt {
                if encoded_alt <= prev {
                    return Err(format!(
                        "alternate_hdr_headroom_log2: {} is not strictly greater than previous alternate_hdr_headroom_log2: {} for alternate image {}",
                        rule.alternate_hdr_headroom_log2,
                        self.rules[a - 1].alternate_hdr_headroom_log2,
                        a
                    ));
                }
            }
            prev_encoded_alt = Some(encoded_alt);
            writer.write_float(rule.alternate_hdr_headroom_log2 * HDR_HEADROOM_SCALE);

            // smpte_st_2094_50_component_mixing(a)
            if a == 0 || !has_common_mix_params_flag {
                let mix = &rule.mix;
                let mix_params =
                    [mix.rgb[0], mix.rgb[1], mix.rgb[2], mix.max, mix.min, mix.component];
                let mut max_c = 0.0f32;
                for &c in &mix_params {
                    if !(0.0..=1.0).contains(&c) {
                        return Err(format!("mix component {} is out of range [0, 1]", c));
                    }
                    max_c = max_c.max(c);
                }
                if max_c == 0.0 {
                    return Err(format!(
                        "mix components must have a positive sum for alternate image {}",
                        a
                    ));
                }

                let component_mixing_type = mix.mix_type();
                writer.write(component_mixing_type as u16, 2);
                if component_mixing_type != 3 {
                    writer.write(0, 6);
                } else {
                    // normalize and write has_component_mixing_coefficient_flag.
                    for &c in &mix_params {
                        writer.write_bit(c != 0.0);
                    }
                    for &c in &mix_params {
                        if c != 0.0 {
                            writer.write_float(c / max_c * MIX_PARAM_SCALE);
                        }
                    }
                }
            }

            // smpte_st_2094_50_control_point_curve(a)
            if a == 0 || !has_common_curve_params_flag {
                if rule.curve.is_empty() || rule.curve.len() > MAX_CURVE_SIZE {
                    return Err(format!(
                        "curve size {} is > {} or == 0 for alternate image {}",
                        rule.curve.len(),
                        MAX_CURVE_SIZE,
                        a
                    ));
                }
                writer.write((rule.curve.len() - 1) as u16, 5);
                writer.write_bit(rule.use_pchip_slope);
                writer.write(0, 2);
                for (c, point) in rule.curve.iter().enumerate() {
                    if !(MIN_CONTROL_POINT_X..=MAX_CONTROL_POINT_X).contains(&point.x) {
                        return Err(format!(
                            "gain_curve_control_points_x: {} is out of range [{}, {}] for alternate image {}",
                            point.x, MIN_CONTROL_POINT_X, MAX_CONTROL_POINT_X, a
                        ));
                    }
                    if c > 0 && point.x < rule.curve[c - 1].x {
                        return Err(format!(
                            "gain_curve_control_points_x: {} is less than previous x: {} for alternate image {}",
                            point.x,
                            rule.curve[c - 1].x,
                            a
                        ));
                    }
                    // gain_curve_control_points_x[a][c]
                    writer.write_float(point.x * CONTROL_POINT_X_SCALE);
                }
            }

            let expected_y_sign =
                if self.baseline_hdr_headroom_log2 < rule.alternate_hdr_headroom_log2 {
                    1.0
                } else {
                    -1.0
                };

            let mut prev_encoded_x_y: Option<(u16, u16)> = None;
            for point in rule.curve.iter() {
                if !(MIN_CONTROL_POINT_Y..=MAX_CONTROL_POINT_Y).contains(&point.y) {
                    return Err(format!(
                        "gain_curve_control_points_y: {} is out of range [{}, {}] for alternate image {}",
                        point.y, MIN_CONTROL_POINT_Y, MAX_CONTROL_POINT_Y, a
                    ));
                }
                let y_sign = if point.y >= 0.0 { 1.0 } else { -1.0 };
                if y_sign != expected_y_sign && point.y.abs() > 1e-6 {
                    return Err(format!(
                        "Sign of y does not match expected sign {} based on altr headroom {} and baseline headroom {} for altr index {}, point (x={}, y={})",
                        expected_y_sign, rule.alternate_hdr_headroom_log2, self.baseline_hdr_headroom_log2, a, point.x, point.y
                    ));
                }
                let encoded_x = encoded_float(point.x, CONTROL_POINT_X_SCALE);
                let encoded_y = encoded_float(point.y, CONTROL_POINT_Y_SCALE);
                if let Some((prev_x, prev_y)) = prev_encoded_x_y {
                    if encoded_x == prev_x && encoded_y != prev_y {
                        return Err(format!(
                            "gain_curve_control_points_y differs for equal encoded x ({}) in alternate image {}",
                            point.x, a
                        ));
                    }
                }
                prev_encoded_x_y = Some((encoded_x, encoded_y));
                // gain_curve_control_points_y[a][c]
                writer.write_float(point.y * y_sign * CONTROL_POINT_Y_SCALE);
            }

            if !rule.use_pchip_slope {
                for point in rule.curve.iter() {
                    if !point.m.is_finite() {
                        return Err(format!(
                            "gain_curve_control_points_m: {} is not finite for alternate image {}",
                            point.m, a
                        ));
                    }
                    // gain_curve_control_points_theta[a][c]
                    writer
                        .write_float((point.m.atan() + PI / 2.0) * CONTROL_POINT_THETA_SCALE / PI);
                }
            }
        }

        Ok(writer.get_data())
    }

    /// Deserializes dynamic metadata from the SMPTE ST 2094-50 binary format.
    fn from_st2094_50(data: &[u8]) -> Result<DynamicMetadata, String> {
        let mut metadata = DynamicMetadata::default();
        let mut reader = BitReader::new(data);

        reader.skip(3)?; // application_version
        let minimum_application_version = reader.read_literal(3)?;
        reader.skip(2)?; // reserved
        if minimum_application_version > MINIMUM_APPLICATION_VERSION {
            return Err("Unsupported minimum_application_version".to_string());
        }

        let has_custom_hdr_ref_white_flag = reader.read_bit()?;
        metadata.has_adaptive_tone_map_flag = reader.read_bit()?;
        reader.skip(6)?; // reserved

        if has_custom_hdr_ref_white_flag {
            let hdr_ref_white_scaled = reader.read_literal(16)?;
            metadata.hdr_reference_white = (hdr_ref_white_scaled as f32)
                .clamp(MIN_ENCODED_HDR_REFERENCE_WHITE, MAX_ENCODED_HDR_REFERENCE_WHITE)
                / HDR_REFERENCE_WHITE_SCALE;
        } else {
            metadata.hdr_reference_white = DEFAULT_HDR_REFERENCE_WHITE;
        }

        if !metadata.has_adaptive_tone_map_flag {
            return Ok(metadata);
        }

        let baseline_hdr_headroom_log2_scaled =
            reader.read_literal(16)?.min(MAX_ENCODED_HDR_HEADROOM);
        metadata.baseline_hdr_headroom_log2 =
            baseline_hdr_headroom_log2_scaled as f32 / HDR_HEADROOM_SCALE;
        metadata.use_reference_white_tone_mapping_flag = reader.read_bit()?;
        if metadata.use_reference_white_tone_mapping_flag {
            reader.skip(7)?;
            metadata.populate_using_rwtm();
            return Ok(metadata);
        }

        let num_alternate_images = std::cmp::min(reader.read_literal(3)? as usize, MAX_RULES_SIZE);
        metadata.rules.resize(num_alternate_images, ToneMappingRule::default());

        let mode = reader.read_literal(2)? as usize;
        let has_common_mix_params_flag = reader.read_bit()?;
        let has_common_curve_params_flag = reader.read_bit()?;

        if mode == 3 {
            for r in 0..8 {
                let scaled = reader.read_literal(16)?;
                metadata.gain_application_space_chromaticities[r] =
                    (scaled as f32).min(CHROMATICITY_SCALE) / CHROMATICITY_SCALE;
            }
        } else {
            metadata.gain_application_space_chromaticities =
                GAIN_APPLICATION_SPACE_CHROMATICITIES[mode];
        }

        let mut mix_params_0 = [0.0; NUM_MIX_PARAMS];
        let mut num_pts_m1_0 = 0;
        let mut use_pchip_slope_0 = false;
        let mut curve_x_0_scaled = Vec::<i32>::new();

        let mut prev_alt_scaled: Option<i32> = None;
        for a in 0..num_alternate_images {
            let alternate_hdr_headroom_log2_scaled =
                reader.read_literal(16)?.min(MAX_ENCODED_HDR_HEADROOM);
            if alternate_hdr_headroom_log2_scaled == baseline_hdr_headroom_log2_scaled {
                return Err(format!(
                    "alternate_hdr_headroom_log2 equals baseline_hdr_headroom_log2 ({}) for alternate image {}",
                    metadata.baseline_hdr_headroom_log2, a
                ));
            }
            if let Some(prev) = prev_alt_scaled {
                if alternate_hdr_headroom_log2_scaled <= prev {
                    return Err(format!(
                        "alternate_hdr_headroom_log2 is not strictly increasing for alternate image {}",
                        a
                    ));
                }
            }
            prev_alt_scaled = Some(alternate_hdr_headroom_log2_scaled);
            metadata.rules[a].alternate_hdr_headroom_log2 =
                alternate_hdr_headroom_log2_scaled as f32 / HDR_HEADROOM_SCALE;

            let mix_params;
            if a == 0 || !has_common_mix_params_flag {
                let component_mixing_type = reader.read_literal(2)?;
                if component_mixing_type != 3 {
                    reader.skip(6)?;
                }

                mix_params = match component_mixing_type {
                    0 => [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                    1 => [0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                    2 => {
                        let kw = MIX_TYPE_2_RGB_WEIGHT;
                        [kw, kw, kw, 0.5, 0.0, 0.0]
                    }
                    _ => {
                        let mut flags = [false; NUM_MIX_PARAMS];
                        for flag in flags.iter_mut() {
                            *flag = reader.read_bit()?;
                        }
                        let mut params_i = [0; NUM_MIX_PARAMS];
                        let mut sum = 0;
                        for i in 0..NUM_MIX_PARAMS {
                            if flags[i] {
                                params_i[i] = reader.read_literal(16)?.min(MIX_PARAM_SCALE as i32);
                                sum += params_i[i];
                            }
                        }
                        if sum == 0 {
                            return Err("sum_mix_params is 0".to_string());
                        }
                        let mut params = [0.0; NUM_MIX_PARAMS];
                        for i in 0..NUM_MIX_PARAMS {
                            params[i] = (params_i[i] as f64 / sum as f64) as f32;
                        }
                        params
                    }
                };
                if a == 0 {
                    mix_params_0 = mix_params;
                }
            } else {
                mix_params = mix_params_0;
            }
            metadata.rules[a].mix = ComponentMix {
                rgb: [mix_params[0], mix_params[1], mix_params[2]],
                max: mix_params[3],
                min: mix_params[4],
                component: mix_params[5],
            };

            let num_pts_m1;
            let mut curve_x_scaled = Vec::<i32>::new();
            if a == 0 || !has_common_curve_params_flag {
                num_pts_m1 = reader.read_literal(5)? as usize;
                metadata.rules[a].use_pchip_slope = reader.read_bit()?;
                reader.skip(2)?;
                metadata.rules[a].curve.resize(num_pts_m1 + 1, ControlPoint::default());
                curve_x_scaled.reserve(num_pts_m1 + 1);
                for (i, pt) in metadata.rules[a].curve.iter_mut().enumerate() {
                    let x_scaled = reader.read_literal(16)?.min(MAX_ENCODED_CONTROL_POINT_X);
                    if i > 0 && x_scaled < curve_x_scaled[i - 1] {
                        return Err(format!(
                            "gain_curve_control_points_x is not non-decreasing for alternate image {}",
                            a
                        ));
                    }
                    curve_x_scaled.push(x_scaled);
                    pt.x = x_scaled as f32 / CONTROL_POINT_X_SCALE;
                }
                if a == 0 {
                    num_pts_m1_0 = num_pts_m1;
                    use_pchip_slope_0 = metadata.rules[a].use_pchip_slope;
                    curve_x_0_scaled = curve_x_scaled.clone();
                }
            } else {
                num_pts_m1 = num_pts_m1_0;
                metadata.rules[a].use_pchip_slope = use_pchip_slope_0;
                metadata.rules[a].curve.resize(num_pts_m1 + 1, ControlPoint::default());
                curve_x_scaled = curve_x_0_scaled.clone();
                for (i, &x_scaled) in curve_x_scaled.iter().enumerate() {
                    metadata.rules[a].curve[i].x = x_scaled as f32 / CONTROL_POINT_X_SCALE;
                }
            }

            let sign = if metadata.baseline_hdr_headroom_log2
                < metadata.rules[a].alternate_hdr_headroom_log2
            {
                1.0
            } else {
                -1.0
            };
            let mut prev_y_scaled: Option<i32> = None;
            for i in 0..=num_pts_m1 {
                let y_scaled = reader.read_literal(16)?.min(MAX_ENCODED_CONTROL_POINT_Y);
                if let Some(prev_y) = prev_y_scaled {
                    if curve_x_scaled[i] == curve_x_scaled[i - 1] && y_scaled != prev_y {
                        return Err(format!(
                            "gain_curve_control_points_y differs for equal x in alternate image {}",
                            a
                        ));
                    }
                }
                prev_y_scaled = Some(y_scaled);
                metadata.rules[a].curve[i].y = y_scaled as f32 / CONTROL_POINT_Y_SCALE * sign;
            }
            if !metadata.rules[a].use_pchip_slope {
                for i in 0..=num_pts_m1 {
                    let theta_scaled = reader.read_literal(16)?;
                    metadata.rules[a].curve[i].m = ((theta_scaled
                        .clamp(MIN_ENCODED_CONTROL_POINT_THETA, MAX_ENCODED_CONTROL_POINT_THETA)
                        as f32)
                        * PI
                        / CONTROL_POINT_THETA_SCALE
                        - PI / 2.0)
                        .tan();
                }
            }
        }

        Ok(metadata)
    }
}

/// Foreign function interface wrapper for `DynamicMetadata::populate_using_rwtm`.
pub fn dynamic_metadata_populate_using_rwtm(metadata: &mut DynamicMetadata) {
    metadata.populate_using_rwtm();
}

/// Bit manipulation utility for writing packed bitstreams.
struct BitWriter {
    /// The output byte buffer accumulating the packed bitstream.
    buffer: Vec<u8>,
    /// Temporary bit buffer holding unaligned bits before writing to the byte buffer.
    bit_buffer: u64,
    /// The current number of valid bits stored in `bit_buffer`.
    bit_count: i8,
}

impl BitWriter {
    fn new() -> Self {
        Self { buffer: Vec::new(), bit_buffer: 0, bit_count: 0 }
    }

    fn write(&mut self, value: u16, num_bits: i8) {
        if num_bits <= 0 {
            return;
        }
        self.bit_count += num_bits;
        self.bit_buffer = (self.bit_buffer << num_bits) | (value as u64 & ((1u64 << num_bits) - 1));
        while self.bit_count >= 8 {
            let byte = ((self.bit_buffer >> (self.bit_count - 8)) & 0xFF) as u8;
            self.buffer.push(byte);
            self.bit_count -= 8;
        }
    }

    /// Writes a float that fits in the u16 range.
    fn write_float(&mut self, value: f32) {
        assert!(value >= 0.0);
        self.write(value.round() as u16, 16);
    }

    fn write_bit(&mut self, value: bool) {
        self.write(value as u16, 1);
    }

    fn get_data(mut self) -> Vec<u8> {
        if self.bit_count > 0 {
            // Pad with zeros.
            let byte = ((self.bit_buffer << (8 - self.bit_count)) & 0xFF) as u8;
            self.buffer.push(byte);
            self.bit_buffer = 0;
            self.bit_count = 0;
        }
        self.buffer
    }
}

/// Basic bit reader utility used for deserialization of packed bitstreams.
struct BitReader<'a> {
    /// The input packed bitstream slice being read.
    data: &'a [u8],
    /// Current byte offset within the input data.
    byte_pos: usize,
    /// Current bit offset within the current byte.
    bit_pos: i8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, byte_pos: 0, bit_pos: 0 }
    }

    fn read_literal(&mut self, num_bits: i8) -> Result<i32, String> {
        let mut value: i32 = 0;
        for _ in 0..num_bits {
            if self.byte_pos >= self.data.len() {
                return Err("Reading past end of data".to_string());
            }
            let byte = self.data[self.byte_pos];
            value = (value << 1) | (((byte >> (7 - self.bit_pos)) & 1) as i32);
            self.bit_pos += 1;
            if self.bit_pos == 8 {
                self.byte_pos += 1;
                self.bit_pos = 0;
            }
        }
        Ok(value)
    }

    fn read_bit(&mut self) -> Result<bool, String> {
        Ok(self.read_literal(1)? != 0)
    }

    fn skip(&mut self, num_bits: i8) -> Result<(), String> {
        for _ in 0..num_bits {
            if self.byte_pos >= self.data.len() {
                return Err("Reading past end of data".to_string());
            }
            self.bit_pos += 1;
            if self.bit_pos == 8 {
                self.byte_pos += 1;
                self.bit_pos = 0;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use googletest::prelude::*;

    #[gtest]
    fn test_valid_metadata() {
        let metadata = DynamicMetadata {
            has_adaptive_tone_map_flag: true,
            hdr_reference_white: 1000.0,
            baseline_hdr_headroom_log2: 2.0,
            gain_application_space_chromaticities: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.3, 0.3],
            ..Default::default()
        };
        expect_true!(metadata.is_valid());
    }

    #[gtest]
    fn test_invalid_reference_white() {
        let mut metadata = DynamicMetadata {
            hdr_reference_white: 0.0,
            baseline_hdr_headroom_log2: 2.0,
            gain_application_space_chromaticities: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.3, 0.3],
            ..Default::default()
        };
        for invalid in [
            0.0,
            0.05,
            -1.0,
            MAX_HDR_REFERENCE_WHITE + 1.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            metadata.hdr_reference_white = invalid;
            expect_false!(metadata.is_valid());
            expect_true!(metadata.to_st2094_50().is_err());
        }
    }

    #[gtest]
    fn test_white_point_outside() {
        let metadata = DynamicMetadata {
            has_adaptive_tone_map_flag: true,
            hdr_reference_white: 1000.0,
            baseline_hdr_headroom_log2: 2.0,
            gain_application_space_chromaticities: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.6, 0.6],
            ..Default::default()
        };
        expect_false!(metadata.is_valid());
    }

    #[gtest]
    fn test_tone_mapping_rule_invalid_curve_x_order() {
        let rule = ToneMappingRule {
            alternate_hdr_headroom_log2: 1.0,
            curve: vec![
                ControlPoint { x: 2.0, y: 1.0, m: 0.0 },
                ControlPoint { x: 1.0, y: 2.0, m: 0.0 }, // x decreases
            ],
            ..Default::default()
        };
        expect_false!(rule.is_valid());
    }

    #[gtest]
    fn test_tone_mapping_rule_invalid_curve_same_x_different_y() {
        let rule = ToneMappingRule {
            alternate_hdr_headroom_log2: 1.0,
            mix: ComponentMix { max: 1.0, ..Default::default() },
            curve: vec![
                ControlPoint { x: 1.0, y: 1.0, m: 0.0 },
                ControlPoint { x: 1.0, y: 2.0, m: 0.0 }, // Same x, different y
            ],
            ..Default::default()
        };
        expect_false!(rule.is_valid());

        // Same x, opposite-sign y with equal magnitude.
        let opposite_sign = ToneMappingRule {
            alternate_hdr_headroom_log2: 1.0,
            mix: ComponentMix { max: 1.0, ..Default::default() },
            curve: vec![
                ControlPoint { x: 1.0, y: -1.0, m: 0.0 },
                ControlPoint { x: 1.0, y: 1.0, m: 0.0 },
            ],
            ..Default::default()
        };
        expect_false!(opposite_sign.is_valid());
    }

    #[gtest]
    fn test_gain_curve_sign_should_constraint() {
        let mut metadata = DynamicMetadata {
            has_adaptive_tone_map_flag: true,
            hdr_reference_white: 1000.0,
            baseline_hdr_headroom_log2: 2.0,
            gain_application_space_chromaticities: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.3, 0.3],
            ..Default::default()
        };

        let rule = ToneMappingRule {
            alternate_hdr_headroom_log2: 3.0,
            mix: ComponentMix { max: 1.0, ..Default::default() },
            curve: vec![ControlPoint { x: 1.0, y: -0.1, m: 0.0 }],
            ..Default::default()
        };
        metadata.rules.push(rule);

        expect_false!(metadata.is_valid());
    }

    #[gtest]
    fn test_headroom_precision_rounding() {
        // baseline = 2.0 -> encoded = 20000
        // alt = 2.000001 -> encoded = 20000
        // They should be considered equal and thus invalid.
        let mut metadata = DynamicMetadata {
            has_adaptive_tone_map_flag: true,
            hdr_reference_white: 1000.0,
            baseline_hdr_headroom_log2: 2.0,
            gain_application_space_chromaticities: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.3, 0.3],
            ..Default::default()
        };
        metadata.rules.push(ToneMappingRule {
            alternate_hdr_headroom_log2: 2.000001,
            mix: ComponentMix { max: 1.0, ..Default::default() },
            curve: vec![ControlPoint { x: 1.0, y: 0.0, m: 0.0 }],
            use_pchip_slope: true,
        });
        expect_false!(metadata.is_valid());
        expect_true!(metadata.to_st2094_50().is_err());
    }

    #[gtest]
    fn test_gain_application_space_chromaticities_presets() {
        for (expected_mode, chrom) in GAIN_APPLICATION_SPACE_CHROMATICITIES.iter().enumerate() {
            let metadata = DynamicMetadata {
                has_adaptive_tone_map_flag: true,
                hdr_reference_white: DEFAULT_HDR_REFERENCE_WHITE,
                baseline_hdr_headroom_log2: 2.0,
                gain_application_space_chromaticities: *chrom,
                ..Default::default()
            };
            expect_true!(metadata.is_valid());
            expect_eq!(metadata.gain_application_space_chromaticities_mode(), expected_mode as i32);
        }
    }

    #[gtest]
    fn test_tone_mapping_rule_non_finite_slopes() {
        for bad_slope in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut rule = ToneMappingRule {
                alternate_hdr_headroom_log2: 3.0,
                mix: ComponentMix { max: 1.0, ..Default::default() },
                curve: vec![
                    ControlPoint { x: 0.0, y: 0.0, m: 0.0 },
                    ControlPoint { x: 1.0, y: 0.5, m: bad_slope },
                ],
                use_pchip_slope: false,
            };
            expect_false!(rule.is_valid());

            let mut metadata = DynamicMetadata {
                has_adaptive_tone_map_flag: true,
                hdr_reference_white: DEFAULT_HDR_REFERENCE_WHITE,
                baseline_hdr_headroom_log2: 2.0,
                gain_application_space_chromaticities: CHROMATICITIES_REC2020,
                rules: vec![rule.clone()],
                ..Default::default()
            };
            expect_false!(metadata.is_valid());
            expect_true!(metadata.to_st2094_50().is_err());

            // When use_pchip_slope is true, slopes are recomputed via PCHIP and ignored.
            rule.use_pchip_slope = true;
            expect_true!(rule.is_valid());
            metadata.rules[0].use_pchip_slope = true;
            expect_true!(metadata.is_valid());
            expect_true!(metadata.to_st2094_50().is_ok());
        }
    }

    #[gtest]
    fn test_to_st2094_50_rejects_non_finite_fields() {
        let valid_metadata = || DynamicMetadata {
            has_adaptive_tone_map_flag: true,
            hdr_reference_white: DEFAULT_HDR_REFERENCE_WHITE,
            baseline_hdr_headroom_log2: 2.0,
            gain_application_space_chromaticities: CHROMATICITIES_REC2020,
            rules: vec![ToneMappingRule {
                alternate_hdr_headroom_log2: 3.0,
                mix: ComponentMix { max: 1.0, ..Default::default() },
                curve: vec![
                    ControlPoint { x: 0.0, y: 0.0, m: 0.5 },
                    ControlPoint { x: 1.0, y: 0.5, m: 0.5 },
                ],
                use_pchip_slope: false,
            }],
            ..Default::default()
        };

        for non_finite in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut m = valid_metadata();
            m.baseline_hdr_headroom_log2 = non_finite;
            expect_false!(m.is_valid());
            expect_true!(m.to_st2094_50().is_err());

            let mut m = valid_metadata();
            m.rules[0].alternate_hdr_headroom_log2 = non_finite;
            expect_false!(m.is_valid());
            expect_true!(m.to_st2094_50().is_err());

            let mut m = valid_metadata();
            m.rules[0].mix = ComponentMix {
                rgb: [non_finite, non_finite, non_finite],
                max: 0.5,
                min: 0.0,
                component: 0.0,
            };
            expect_false!(m.is_valid());
            expect_true!(m.to_st2094_50().is_err());

            let mut m = valid_metadata();
            m.rules[0].curve[1].x = non_finite;
            expect_false!(m.is_valid());
            expect_true!(m.to_st2094_50().is_err());

            let mut m = valid_metadata();
            m.rules[0].curve[1].y = non_finite;
            expect_false!(m.is_valid());
            expect_true!(m.to_st2094_50().is_err());
        }
    }

    /// Returns the mix of the first rule after serializing and deserializing a single-rule metadata
    /// using `mix`.
    fn mix_round_trip(mix: ComponentMix) -> ComponentMix {
        let metadata = DynamicMetadata {
            hdr_reference_white: DEFAULT_HDR_REFERENCE_WHITE,
            has_adaptive_tone_map_flag: true,
            baseline_hdr_headroom_log2: DEFAULT_BASELINE_HDR_HEADROOM_LOG2,
            gain_application_space_chromaticities: CHROMATICITIES_REC2020,
            rules: vec![ToneMappingRule {
                alternate_hdr_headroom_log2: 1.0,
                curve: vec![ControlPoint { x: 1.0, y: 0.5, m: 0.0 }],
                use_pchip_slope: true,
                mix,
            }],
            ..Default::default()
        };
        let data = metadata.to_st2094_50().unwrap();
        DynamicMetadata::from_st2094_50(&data).unwrap().rules[0].mix
    }

    #[gtest]
    fn test_mix_type() {
        let max_rgb = ComponentMix { max: 1.0, ..Default::default() };
        expect_eq!(max_rgb.mix_type(), 0);
        let component = ComponentMix { component: 1.0, ..Default::default() };
        expect_eq!(component.mix_type(), 1);
        let type_2 =
            ComponentMix { rgb: [MIX_TYPE_2_RGB_WEIGHT; 3], max: 0.5, ..Default::default() };
        expect_eq!(type_2.mix_type(), 2);
        // Equal R, G and B weights with max = 0.5 are not type 2 unless the weights are 1/6.
        let max_rgb_scaled = ComponentMix { max: 0.5, ..Default::default() };
        expect_eq!(max_rgb_scaled.mix_type(), 3);
        let equal_rgb = ComponentMix { rgb: [0.25; 3], max: 0.5, ..Default::default() };
        expect_eq!(equal_rgb.mix_type(), 3);
    }

    #[gtest]
    fn test_mix_round_trip_preserves_type_2() {
        let mix = ComponentMix { rgb: [MIX_TYPE_2_RGB_WEIGHT; 3], max: 0.5, ..Default::default() };
        expect_eq!(mix_round_trip(mix), mix);
    }

    #[gtest]
    fn test_mix_round_trip_scaled_max_rgb() {
        // Mixes are normalized by their sum, so this is equivalent to max(R, G, B) alone.
        let mix = ComponentMix { max: 0.5, ..Default::default() };
        expect_eq!(mix_round_trip(mix), ComponentMix { max: 1.0, ..Default::default() });
    }

    #[gtest]
    fn test_mix_round_trip_equal_rgb_weights() {
        let mix = ComponentMix { rgb: [0.25; 3], max: 0.5, ..Default::default() };
        let decoded = mix_round_trip(mix);
        // Normalized by the sum of 1.25.
        for c in decoded.rgb {
            expect_float_eq!(c, 0.2);
        }
        expect_float_eq!(decoded.max, 0.4);
        expect_eq!(decoded.min, 0.0);
        expect_eq!(decoded.component, 0.0);
    }

    #[gtest]
    fn test_no_adaptive_tone_map_is_valid_and_round_trips() {
        for hdr_reference_white in [DEFAULT_HDR_REFERENCE_WHITE, 500.0] {
            let metadata = DynamicMetadata {
                hdr_reference_white,
                has_adaptive_tone_map_flag: false,
                ..Default::default()
            };
            expect_true!(metadata.is_valid());
            let data = metadata.to_st2094_50().unwrap();
            let decoded = DynamicMetadata::from_st2094_50(&data).unwrap();
            expect_true!(decoded.is_valid());
            expect_false!(decoded.has_adaptive_tone_map_flag);
            expect_eq!(decoded.hdr_reference_white, hdr_reference_white);
        }

        // Unused adaptive tone mapping fields are ignored when has_adaptive_tone_map_flag is false.
        let metadata_with_unused_fields = DynamicMetadata {
            hdr_reference_white: DEFAULT_HDR_REFERENCE_WHITE,
            has_adaptive_tone_map_flag: false,
            baseline_hdr_headroom_log2: -1.0,
            gain_application_space_chromaticities: [0.0; 8],
            ..Default::default()
        };
        expect_true!(metadata_with_unused_fields.is_valid());
        let data = metadata_with_unused_fields.to_st2094_50().unwrap();
        let decoded = DynamicMetadata::from_st2094_50(&data).unwrap();
        expect_true!(decoded.is_valid());
    }

    #[gtest]
    fn test_to_st2094_50_rejects_unordered_and_baseline_headrooms() {
        let make_rule = |alt_headroom: f32, y: f32| ToneMappingRule {
            alternate_hdr_headroom_log2: alt_headroom,
            mix: ComponentMix { max: 1.0, ..Default::default() },
            curve: vec![ControlPoint { x: 1.0, y, m: 0.0 }],
            use_pchip_slope: true,
        };
        let make_metadata = |baseline: f32, rules: Vec<ToneMappingRule>| DynamicMetadata {
            hdr_reference_white: DEFAULT_HDR_REFERENCE_WHITE,
            has_adaptive_tone_map_flag: true,
            baseline_hdr_headroom_log2: baseline,
            gain_application_space_chromaticities: CHROMATICITIES_REC2020,
            rules,
            ..Default::default()
        };

        // Decreasing alternate headrooms (1.5 then 0.0).
        let decreasing = make_metadata(3.0, vec![make_rule(1.5, -0.5), make_rule(0.0, -1.0)]);
        expect_false!(decreasing.is_valid());
        expect_true!(decreasing.to_st2094_50().is_err());

        // Equal alternate headrooms (exact and via encoding precision rounding).
        let duplicate = make_metadata(3.0, vec![make_rule(1.0, -0.5), make_rule(1.0, -0.5)]);
        expect_false!(duplicate.is_valid());
        expect_true!(duplicate.to_st2094_50().is_err());

        let rounded_duplicate =
            make_metadata(3.0, vec![make_rule(1.0, -0.5), make_rule(1.00001, -0.5)]);
        expect_false!(rounded_duplicate.is_valid());
        expect_true!(rounded_duplicate.to_st2094_50().is_err());

        // Alternate headroom equal to baseline.
        let equals_baseline = make_metadata(2.0, vec![make_rule(2.0, 0.0)]);
        expect_false!(equals_baseline.is_valid());
        expect_true!(equals_baseline.to_st2094_50().is_err());

        // Valid strictly increasing alternate headrooms serialize and round-trip cleanly.
        let increasing = make_metadata(3.0, vec![make_rule(0.0, -1.0), make_rule(1.5, -0.5)]);
        expect_true!(increasing.is_valid());
        let data = increasing.to_st2094_50().unwrap();
        let decoded = DynamicMetadata::from_st2094_50(&data).unwrap();
        expect_true!(decoded.is_valid());
    }

    #[gtest]
    fn test_from_st2094_50_rejects_unordered_and_baseline_headrooms() {
        let make_stream = |baseline_scaled: u16, alt_headrooms_scaled: &[u16]| -> Vec<u8> {
            let mut writer = BitWriter::new();
            writer.write(0, 8); // application_version, minimum_application_version, reserved
            writer.write_bit(false); // has_custom_hdr_reference_white_flag
            writer.write_bit(true); // has_adaptive_tone_map_flag
            writer.write(0, 6); // reserved
            writer.write(baseline_scaled, 16);
            writer.write_bit(false); // use_reference_white_tone_mapping_flag
            writer.write(alt_headrooms_scaled.len() as u16, 3);
            writer.write(2, 2); // Rec. 2020 chromaticities
            writer.write_bit(false); // has_common_mix_params_flag
            writer.write_bit(false); // has_common_curve_params_flag
            for &alt in alt_headrooms_scaled {
                writer.write(alt, 16);
                writer.write(0, 2); // component_mixing_type = 0 (maxRGB)
                writer.write(0, 6);
                writer.write(0, 5); // 1 control point
                writer.write_bit(true); // use_pchip_slope
                writer.write(0, 2);
                writer.write(1000, 16); // x = 1.0
                writer.write(5000, 16); // |y| = 0.5
            }
            writer.get_data()
        };

        // Decreasing alternate headrooms (1.5 then 0.0).
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(30000, &[15000, 0])).is_err());
        // Duplicate alternate headrooms (1.5 then 1.5).
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(30000, &[15000, 15000])).is_err());
        // Alternate headroom equal to baseline (2.0).
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(20000, &[20000])).is_err());
        // Out-of-range values that clamp to the same 6.0 ceiling.
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(65000, &[60000])).is_err());
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(20000, &[61000, 62000])).is_err());
        // Strictly increasing alternate headrooms succeed and are valid.
        let valid = DynamicMetadata::from_st2094_50(&make_stream(30000, &[0, 15000])).unwrap();
        expect_true!(valid.is_valid());
    }

    #[gtest]
    fn test_to_st2094_50_rejects_zero_mix() {
        let metadata = DynamicMetadata {
            hdr_reference_white: DEFAULT_HDR_REFERENCE_WHITE,
            has_adaptive_tone_map_flag: true,
            baseline_hdr_headroom_log2: DEFAULT_BASELINE_HDR_HEADROOM_LOG2,
            gain_application_space_chromaticities: CHROMATICITIES_REC2020,
            rules: vec![ToneMappingRule {
                alternate_hdr_headroom_log2: 1.0,
                curve: vec![ControlPoint { x: 1.0, y: 0.5, m: 0.0 }],
                use_pchip_slope: true,
                mix: ComponentMix::default(),
            }],
            ..Default::default()
        };
        expect_false!(metadata.is_valid());
        expect_true!(metadata.to_st2094_50().is_err());
    }

    #[gtest]
    fn test_to_st2094_50_rejects_invalid_curve_points() {
        let make_metadata = |rules: Vec<ToneMappingRule>| DynamicMetadata {
            hdr_reference_white: DEFAULT_HDR_REFERENCE_WHITE,
            has_adaptive_tone_map_flag: true,
            baseline_hdr_headroom_log2: 3.0,
            gain_application_space_chromaticities: CHROMATICITIES_REC2020,
            rules,
            ..Default::default()
        };
        let make_rule = |alt_headroom: f32, pts: &[(f32, f32)]| ToneMappingRule {
            alternate_hdr_headroom_log2: alt_headroom,
            mix: ComponentMix { max: 1.0, ..Default::default() },
            curve: pts.iter().map(|&(x, y)| ControlPoint { x, y, m: 0.0 }).collect(),
            use_pchip_slope: true,
        };

        // Decreasing x.
        let decreasing_x = make_metadata(vec![make_rule(1.0, &[(2.0, -0.5), (1.0, -0.5)])]);
        expect_false!(decreasing_x.is_valid());
        expect_true!(decreasing_x.to_st2094_50().is_err());

        // Slightly decreasing x that rounds to the same encoded value.
        let slightly_decreasing_x =
            make_metadata(vec![make_rule(1.0, &[(1.0001, -0.5), (1.0, -0.5)])]);
        expect_false!(slightly_decreasing_x.is_valid());
        expect_true!(slightly_decreasing_x.to_st2094_50().is_err());

        // Equal x with different y.
        let same_x_diff_y = make_metadata(vec![make_rule(1.0, &[(1.0, -0.5), (1.0, -0.6)])]);
        expect_false!(same_x_diff_y.is_valid());
        expect_true!(same_x_diff_y.to_st2094_50().is_err());

        // Distinct float x that round to the same encoded x, with different y.
        let rounded_same_x_diff_y =
            make_metadata(vec![make_rule(1.0, &[(1.0, -0.5), (1.0001, -0.6)])]);
        expect_false!(rounded_same_x_diff_y.is_valid());
        expect_true!(rounded_same_x_diff_y.to_st2094_50().is_err());

        // Shared x across rules (has_common_curve_params_flag = true) where rule 1 violates
        // equal-x => equal-y even though rule 0 is valid.
        let shared_x_rule1_invalid = make_metadata(vec![
            make_rule(0.0, &[(1.0, -0.5), (1.0, -0.5)]),
            make_rule(1.5, &[(1.0, -0.5), (1.0, -0.6)]),
        ]);
        expect_false!(shared_x_rule1_invalid.is_valid());
        expect_true!(shared_x_rule1_invalid.to_st2094_50().is_err());

        // Duplicate encoded x with equal encoded y is valid and round-trips cleanly.
        let same_x_same_y = make_metadata(vec![make_rule(1.0, &[(1.0, -0.5), (1.0001, -0.50001)])]);
        expect_true!(same_x_same_y.is_valid());
        let data = same_x_same_y.to_st2094_50().unwrap();
        let decoded = DynamicMetadata::from_st2094_50(&data).unwrap();
        expect_true!(decoded.is_valid());
    }

    #[gtest]
    fn test_from_st2094_50_rejects_invalid_curve_points() {
        let make_stream = |has_common_curve: bool, rules: &[(u16, &[u16], &[u16])]| -> Vec<u8> {
            let mut writer = BitWriter::new();
            writer.write(0, 8); // application_version, minimum_application_version, reserved
            writer.write_bit(false); // has_custom_hdr_reference_white_flag
            writer.write_bit(true); // has_adaptive_tone_map_flag
            writer.write(0, 6); // reserved
            writer.write(30000, 16); // baseline = 3.0
            writer.write_bit(false); // use_reference_white_tone_mapping_flag
            writer.write(rules.len() as u16, 3);
            writer.write(2, 2); // Rec. 2020 chromaticities
            writer.write_bit(false); // has_common_mix_params_flag
            writer.write_bit(has_common_curve);
            for (a, &(alt_scaled, xs, ys)) in rules.iter().enumerate() {
                writer.write(alt_scaled, 16);
                writer.write(0, 2); // component_mixing_type = 0 (maxRGB)
                writer.write(0, 6);
                if a == 0 || !has_common_curve {
                    writer.write((xs.len() - 1) as u16, 5);
                    writer.write_bit(true); // use_pchip_slope
                    writer.write(0, 2);
                    for &x in xs {
                        writer.write(x, 16);
                    }
                }
                for &y in ys {
                    writer.write(y, 16);
                }
            }
            writer.get_data()
        };

        // Decreasing x.
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(
            false,
            &[(10000, &[2000, 1000], &[5000, 5000])],
        ))
        .is_err());

        // Equal x with different y.
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(
            false,
            &[(10000, &[1000, 1000], &[5000, 6000])],
        ))
        .is_err());

        // Out-of-range x values that clamp to 64000, with different y.
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(
            false,
            &[(10000, &[64500, 65000], &[5000, 6000])],
        ))
        .is_err());

        // Shared curve x (has_common_curve_params_flag = true) where rule 1 has differing y
        // at duplicate x.
        expect_true!(DynamicMetadata::from_st2094_50(&make_stream(
            true,
            &[(0, &[1000, 1000], &[5000, 5000]), (15000, &[1000, 1000], &[5000, 6000]),],
        ))
        .is_err());

        // Equal x with equal clamped y (both 61000 and 62000 clamp to 60000) succeeds and is valid.
        let valid = DynamicMetadata::from_st2094_50(&make_stream(
            false,
            &[(10000, &[1000, 1000], &[61000, 62000])],
        ))
        .unwrap();
        expect_true!(valid.is_valid());
    }
}
