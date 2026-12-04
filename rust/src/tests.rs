#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::command_keys::{
        format_extended_code, get_extended_key_code, VC_A, VC_T, VC_U, VC_Y,
    };
    use crate::config::{
        parse_config_file, parse_config_str, GraphPanelSettings, RenderingMode,
        SpecialPanelSettings, ThemeColor, UpdateRate,
    };
    use crate::layout::{place_panel, LayoutCalculator};
    use crate::renderer::format_last_time;
    use crate::statistics::{load_stats_from_file, save_stats_to_file, StatsData};
    use crate::key::Key;
    use std::collections::HashMap;

    #[test]
    fn test_parse_latestnodefault_kps() {
        let p = Path::new("../KeysPerSecond/test/latestnodefault.kps");
        let res = parse_config_file(p).expect("parse latestnodefault.kps");
        assert!(!res.default_used, "no defaults should be used for latestnodefault.kps");
        let c = &res.config;
        assert!(c.overlay);
        assert!(c.track_all_keys);
        assert!(c.track_all_buttons);
        assert_eq!(c.update_rate, UpdateRate::Ms250);
        assert!(c.enable_modifiers);
        assert!(c.windowed);

        assert!(c.theme.custom_colors);
        assert_eq!(c.theme.foreground.to_hex(), "#01020300");
        assert_eq!(c.theme.background.to_hex(), "#68696A00");

        assert_eq!(c.commands.reset_stats, None);
        assert_eq!(c.commands.exit, Some(1179650));
        assert_eq!(c.layout.cell_size, 34);
        assert_eq!(c.layout.border_offset, 4);

        assert_eq!(c.graphs.len(), 2);
        match &c.graphs[0] {
            GraphPanelSettings::Line(lg) => {
                assert_eq!(lg.base.name, "Line Graph");
                assert!(!lg.show_avg);
                assert_eq!(lg.backlog, 45);
                assert_eq!(lg.max_value, 20);
            }
            _ => panic!("expected line graph"),
        }
        match &c.graphs[1] {
            GraphPanelSettings::Cursor(cg) => {
                assert_eq!(cg.base.name, "Cursor Graph");
                assert_eq!(cg.display, "\\Display1");
                assert_eq!(cg.backlog, 1234);
            }
            _ => panic!("expected cursor graph"),
        }

        assert_eq!(c.panels.len(), 5);
        match &c.panels[4] {
            SpecialPanelSettings::Last(l) => {
                assert_eq!(l.base.name, "Last");
                assert_eq!(l.mode, RenderingMode::Diagonal1);
                assert_eq!(l.units, 2);
                assert!(l.show_millis);
            }
            _ => panic!("expected last panel"),
        }

        assert_eq!(c.keys.len(), 2);
        assert_eq!(c.keys[0].keycode, 1048606);
        assert_eq!(c.keys[0].base.name, "A");
        assert!(c.keys[0].visible);
        assert_eq!(c.keys[1].keycode, 1048607);
        assert!(!c.keys[1].visible);

        // Round-trip write and re-parse
        let written = c.write_to_string(false, None);
        let res2 = parse_config_str(&written, None).expect("reparse written");
        assert!(!res2.default_used);
        assert_eq!(res2.config.keys.len(), 2);
        assert_eq!(res2.config.panels.len(), 5);
        assert_eq!(res2.config.graphs.len(), 2);
    }

    #[test]
    fn test_parse_config88_kps() {
        let p = Path::new("../KeysPerSecond/test/config88.kps");
        let res = parse_config_file(p).expect("parse config88.kps");
        let c = &res.config;
        assert!(c.position.parsed);
        assert_eq!(c.position.x, 100);
        assert_eq!(c.position.y, 90);
        // v8.8 line graph backlog 45 frames * 100ms = 4500ms
        match &c.graphs[0] {
            GraphPanelSettings::Line(lg) => assert_eq!(lg.backlog, 4500),
            _ => panic!("expected line graph"),
        }
    }

    #[test]
    fn test_parse_config87_and_legacy() {
        let p87 = Path::new("../KeysPerSecond/test/config87nodefault.kps");
        let r87 = parse_config_file(p87).expect("parse config87nodefault.kps");
        assert!(!r87.config.keys.is_empty());

        let pleg = Path::new("../KeysPerSecond/test/legacy.kps");
        let rleg = parse_config_file(pleg).expect("parse legacy.kps");
        assert!(rleg.config.position.parsed);
        assert_eq!(rleg.config.position.x, 100);
        assert_eq!(rleg.config.position.y, 90);
    }

    #[test]
    fn test_command_keys_and_defaults() {
        let exit = get_extended_key_code(VC_U, false, true, false);
        let hide = get_extended_key_code(VC_Y, false, true, false);
        let pause = get_extended_key_code(VC_T, false, true, false);
        assert_eq!(format_extended_code(exit), "Ctrl + U");
        assert_eq!(format_extended_code(hide), "Ctrl + Y");
        assert_eq!(format_extended_code(pause), "Ctrl + T");
        assert_eq!(get_extended_key_code(VC_A, false, false, false), 1048606);
    }

    #[test]
    fn test_layout_and_place_panel() {
        let mut calc = LayoutCalculator::default();
        // Two 2x3 keys + 1 line graph at (-1 height, -1 width)
        let items = vec![(-1, 0, 2, 3), (-1, 0, 2, 3), (0, -1, -1, 3)];
        calc.compute(items.iter().copied());
        assert_eq!(calc.pixel_width(22), 88);
        assert_eq!(calc.pixel_height(22), 132);
        let bounds = calc.layout_items(88, 132, &items);
        assert_eq!(bounds[0].width, 44);
        assert_eq!(bounds[0].height, 66);
        assert_eq!(bounds[2].x, 0);
        assert_eq!(bounds[2].y, 66);
        assert_eq!(bounds[2].width, 88);
        assert_eq!(bounds[2].height, 66);

        let (px, py) = place_panel(&[(0, 0, 2, 3)]);
        assert_eq!((px, py), (2, 0));
    }

    #[test]
    fn test_last_panel_formatting() {
        assert_eq!(format_last_time(None, 1000, 1, false).0, "-");
        assert_eq!(format_last_time(Some(1000), 1500, 1, true).0, "500ms");
        assert_eq!(format_last_time(Some(0), 65_000, 2, false).0, "1m 5s");
    }

    #[test]
    fn test_stats_roundtrip() {
        let mut keys = HashMap::new();
        keys.insert(1048606, Key::new(42, false, false, false));
        let data = StatsData {
            hits: 42,
            avg: 3.5,
            max: 12,
            n: 12,
            prev: 4,
            current: 1,
            keys,
        };
        let tmp = std::env::temp_dir().join("kps_test_stats.kpsstats");
        save_stats_to_file(&tmp, &data).expect("save stats");
        let loaded = load_stats_from_file(&tmp).expect("load stats");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(loaded.hits, 42);
        assert_eq!(loaded.max, 12);
        assert_eq!(loaded.keys.get(&1048606).unwrap().count, 42);
    }

    #[test]
    fn test_theme_color_hex() {
        let mut tc = ThemeColor::new(0, 255, 255, 1.0);
        assert_eq!(tc.to_hex(), "#00FFFF");
        assert!(!tc.parse_into("#01020380"));
        assert_eq!(tc.r, 1);
        assert_eq!(tc.g, 2);
        assert_eq!(tc.b, 3);
        assert_eq!(tc.alpha_byte(), 0x80);
    }
}
