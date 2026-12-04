#[derive(Debug, Clone, Copy)]
pub struct PanelBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Default)]
pub struct LayoutCalculator {
    pub maxw: i32,
    pub maxh: i32,
    pub extra_width: i32,
    pub extra_height: i32,
}

impl LayoutCalculator {
    pub fn compute<'a, I>(&mut self, items: I)
    where
        I: IntoIterator<Item = (i32, i32, i32, i32)>,
    {
        self.maxw = 0;
        self.maxh = 0;
        self.extra_width = 0;
        self.extra_height = 0;
        for (lx, ly, lw, lh) in items {
            if lx != -1 {
                self.maxw = self.maxw.max(lx + lw);
            } else {
                self.extra_width += lw;
            }
            if ly != -1 {
                self.maxh = self.maxh.max(ly + lh);
            } else {
                self.extra_height += lh;
            }
        }
    }

    pub fn pixel_width(&self, cell_size: i32) -> i32 {
        cell_size * (self.maxw + self.extra_width)
    }

    pub fn pixel_height(&self, cell_size: i32) -> i32 {
        cell_size * (self.maxh + self.extra_height)
    }

    pub fn layout_items(&self, parent_w: i32, parent_h: i32, items: &[(i32, i32, i32, i32)]) -> Vec<PanelBounds> {
        let mut out = Vec::with_capacity(items.len());
        if (self.maxw == 0 && self.extra_width == 0) || (self.maxh == 0 && self.extra_height == 0) {
            return vec![PanelBounds { x: 0, y: 0, width: 0, height: 0 }; items.len()];
        }

        let dx = parent_w as f64 / (self.maxw + self.extra_width) as f64;
        let dy = parent_h as f64 / (self.maxh + self.extra_height) as f64;
        let mut width = self.maxw;
        let mut height = self.maxh;

        for &(lx, ly, lw, lh) in items {
            let bounds = if lx == -1 {
                if ly == -1 {
                    let b = PanelBounds {
                        x: (dx * width as f64).floor() as i32,
                        y: (dy * height as f64).floor() as i32,
                        width: (dx * lw as f64).ceil() as i32,
                        height: (dy * lh as f64).ceil() as i32,
                    };
                    width += lw;
                    height += lh;
                    b
                } else {
                    let b = PanelBounds {
                        x: (dx * width as f64).floor() as i32,
                        y: (if lh == -1 { 0.0 } else { dy } * (self.maxh - ly - lh) as f64).floor() as i32,
                        width: (dx * lw as f64).ceil() as i32,
                        height: (dy * if lh == -1 { self.maxh + self.extra_height } else { lh } as f64).ceil() as i32,
                    };
                    width += lw;
                    b
                }
            } else if ly == -1 {
                let b = PanelBounds {
                    x: (if lw == -1 { 0.0 } else { dx } * lx as f64).floor() as i32,
                    y: (dy * height as f64).floor() as i32,
                    width: (dx * if lw == -1 { self.maxw + self.extra_width } else { lw } as f64).ceil() as i32,
                    height: (dy * lh as f64).ceil() as i32,
                };
                height += lh;
                b
            } else {
                PanelBounds {
                    x: (if lw == -1 { 0.0 } else { dx } * lx as f64).floor() as i32,
                    y: (if lh == -1 { 0.0 } else { dy } * (self.maxh - ly - lh) as f64).floor() as i32,
                    width: (dx * if lw == -1 { self.maxw + self.extra_width } else { lw } as f64).ceil() as i32,
                    height: (dy * if lh == -1 { self.maxh + self.extra_height } else { lh } as f64).ceil() as i32,
                }
            };
            out.push(bounds);
        }
        out
    }
}

/// Matches KeysDialog.placePanel() for placing a 2x3 key panel without overlapping existing panels.
pub fn place_panel(components: &[(i32, i32, i32, i32)]) -> (i32, i32) {
    let w = 2;
    let h = 3;
    let filtered: Vec<(i32, i32, i32, i32)> = components
        .iter()
        .copied()
        .filter(|&(x, y, pw, ph)| !(x == -1 || y == -1 || (pw == -1 && ph == -1)))
        .collect();

    let mut y = 0;
    loop {
        let mut hconf = Vec::new();
        for &(px, py, pw, ph) in &filtered {
            if pw == -1 {
                if !((y + h) <= py || y >= (py + ph)) {
                    hconf.push((px, py, pw, ph));
                }
            }
        }
        if hconf.is_empty() {
            let mut conflicts = Vec::new();
            for &(px, py, pw, ph) in &filtered {
                if !((y + h) <= py || y >= (py + ph)) {
                    conflicts.push((px, py, pw, ph));
                }
            }
            if let Some(x) = find_range(&conflicts, w) {
                return (x, y);
            } else {
                y += 1;
            }
        } else {
            let mut max_end = y;
            for &(_, py, _, ph) in &hconf {
                max_end = max_end.max(py + ph);
            }
            y = max_end;
        }
    }
}

fn find_range(conflicts: &[(i32, i32, i32, i32)], w: i32) -> Option<i32> {
    let mut x = 0;
    'outer: loop {
        for &(px, _, pw, _) in conflicts {
            if !((x + w) <= px || x >= (px + pw)) {
                x += 1;
                if x >= 12 {
                    return None;
                }
                continue 'outer;
            }
        }
        return Some(x);
    }
}
