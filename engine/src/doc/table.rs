use super::*;

pub(super) const TABLE: &str = "table";
pub(super) const CELL: &str = "cell";
const PADDING: f64 = 4.0;
const COLUMN: f64 = 60.0;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Table {
    pub columns: Vec<f64>,
    pub rows: Vec<f64>,
}

const LEAST_COLUMN: f64 = 1e-3;

impl Table {
    fn sound(&self) -> bool {
        let ok = |v: &f64, min: f64| v.is_finite() && *v >= min && *v <= MAX_LENGTH;
        !self.columns.is_empty()
            && !self.rows.is_empty()
            && self.columns.iter().all(|v| ok(v, LEAST_COLUMN))
            && self.rows.iter().all(|v| ok(v, 0.0))
    }
}

fn widen(columns: &mut [f64], w: f64) {
    let n = columns.len() as f64;
    let spare = columns.iter().sum::<f64>() - n * LEAST_COLUMN;
    let more = (w - n * LEAST_COLUMN).max(0.0);
    for c in columns {
        let share = if spare > 1e-9 { (*c - LEAST_COLUMN) / spare } else { 1.0 / n };
        *c = LEAST_COLUMN + share * more;
    }
}

type Cell = [usize; 4];

fn ends(sizes: &[f64]) -> Vec<f64> {
    std::iter::once(0.0)
        .chain(sizes.iter().scan(0.0, |s, v| {
            *s += v;
            Some(*s)
        }))
        .collect()
}

impl Doc {
    pub(super) fn table(&self, id: TreeID) -> Option<Table> {
        from_loro(value(&self.meta(id), TABLE)?).filter(Table::sound)
    }

    pub(super) fn is_cell(&self, id: TreeID) -> bool {
        value(&self.meta(id), CELL).is_some() && self.above_table(id).is_some()
    }

    pub(super) fn above_table(&self, id: TreeID) -> Option<(TreeID, TreeID)> {
        let t = parent_node(self.tree.parent(id)?)?;
        self.table(t)?;
        Some((t, parent_node(self.tree.parent(t)?)?))
    }

    fn cells(&self, id: TreeID, t: &Table) -> Vec<(TreeID, Cell)> {
        let (nc, nr) = (t.columns.len(), t.rows.len());
        self.children(id)
            .into_iter()
            .filter(|&c| self.kind(c) == Some(NodeKind::Text))
            .filter_map(|c| {
                let [x, y, w, h]: Cell = from_loro(value(&self.meta(c), CELL)?)?;
                let (x, y) = (x.min(nc - 1), y.min(nr - 1));
                Some((c, [x, y, w.clamp(1, nc - x), h.clamp(1, nr - y)]))
            })
            .collect()
    }

    fn put_table(&self, id: TreeID, t: &Table) -> Res<()> {
        self.meta(id).insert(TABLE, loro(t)?)?;
        let [x, y, ..] = self.bounds(id);
        let (w, h) = (t.columns.iter().sum(), t.rows.iter().sum());
        self.set_frame(id, [x, y, w, h])
    }

    fn put_cell(&self, id: TreeID, c: Cell) -> Res<()> {
        self.meta(id).insert(CELL, loro(c)?).map_err(err)
    }

    pub(super) fn fill_table(&self, id: TreeID) -> Res<()> {
        let [x, y, w, h] = self.bounds(id);
        let t = Table {
            columns: vec![if w > 0.0 { w / 3.0 } else { COLUMN }; 3],
            rows: vec![h / 3.0; 3],
        };
        let mode = self.color_mode();
        for r in 0..3 {
            for c in 0..3 {
                let n = self.create(&id.to_string(), NewKind::Text, [x, y, 1.0, 1.0])?;
                self.set(
                    n,
                    Props {
                        sizing: Some(Sizing::default()),
                        strokes: Some(vec![Fill::solid(Color::black(mode))]),
                        stroke_weight: Some(0.5),
                        stroke_align: Some(Align::Center),
                        inset_top: Some(PADDING),
                        inset_right: Some(PADDING),
                        inset_bottom: Some(PADDING),
                        inset_left: Some(PADDING),
                        ..Props::default()
                    },
                )?;
                self.put_cell(n, [c, r, 1, 1])?;
            }
        }
        self.put_table(id, &t)
    }

    fn new_cell(&self, table: TreeID, at: Cell, like: TreeID) -> Res<()> {
        let t = self.table(table).ok_or(Error::NoTable)?;
        let before: Vec<_> = (self.cells(table, &t).into_iter())
            .filter(|(_, c)| (c[1], c[0]) < (at[1], at[0]))
            .map(|(c, _)| c)
            .collect();
        let i = (self.children(table).iter()).rposition(|c| before.contains(c));
        let n = self.new_node(table, Some(i.map_or(0, |i| i + 1)))?;
        let m = self.meta(n);
        let from = self.meta(like);
        for (k, v) in from
            .get_value()
            .into_map()
            .ok()
            .into_iter()
            .flat_map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>())
        {
            if !["text", "name", CELL, NEXT, OVERRIDE_OF, ANCHORED].contains(&&*k) {
                m.insert(&k, v)?;
            }
        }
        m.insert_container("text", LoroText::new())?;
        let [x, y, ..] = self.bounds(table);
        self.set_frame(n, [x, y, 1.0, 1.0])?;
        self.put_cell(n, at)
    }

    fn table_of(&self, id: &str) -> Res<(TreeID, Table)> {
        let mut n = self.layer(id)?;
        if self.table(n).is_none() && value(&self.meta(n), CELL).is_some() {
            n = self.tree.parent(n).and_then(parent_node).ok_or(Error::NoTable)?;
        }
        Ok((n, self.table(n).ok_or_else(|| Error::NotInATable { id: id.into() })?))
    }

    pub(super) fn table_insert(&self, id: &str, column: bool, at: usize) -> Res<Vec<String>> {
        let (n, old) = self.table_of(id)?;
        let mut t = old.clone();
        let a = usize::from(!column);
        let sizes = if column { &mut t.columns } else { &mut t.rows };
        if at > sizes.len() {
            return Err(Error::IndexOutsideTable);
        }
        if sizes.len() >= 1000 {
            return Err(Error::TableTooBig);
        }
        sizes.insert(at, sizes[at.saturating_sub(1).min(sizes.len() - 1)]);
        let across = if column { old.rows.len() } else { old.columns.len() };
        let (mut covered, mut like) = (vec![false; across], vec![None; across]);
        for (c, mut cell) in self.cells(n, &old) {
            let (pos, span) = (cell[a], cell[a + 2]);
            let range = cell[1 - a]..cell[1 - a] + cell[3 - a];
            if pos >= at {
                cell[a] += 1;
            } else if pos + span > at {
                cell[a + 2] += 1;
                range.clone().for_each(|i| covered[i] = true);
            }
            if pos + span == at || (at == 0 && pos == 0) {
                range.for_each(|i| like[i] = Some(c));
            }
            self.put_cell(c, cell)?;
        }
        self.put_table(n, &t)?;
        for i in (0..across).filter(|&i| !covered[i]) {
            if let Some(l) = like[i] {
                let mut cell = [0, 0, 1, 1];
                (cell[a], cell[1 - a]) = (at, i);
                self.new_cell(n, cell, l)?;
            }
        }
        Ok(vec![])
    }

    pub(super) fn table_delete(
        &self,
        id: &str,
        column: bool,
        range: [usize; 2],
    ) -> Res<Vec<String>> {
        let (n, t) = self.table_of(id)?;
        let len = if column { t.columns.len() } else { t.rows.len() };
        let [from, to] = range;
        if !(from < to && to <= len) {
            return Err(Error::IndexOutsideTable);
        }
        if to - from == len {
            return Err(Error::TableKeepsOne);
        }
        for at in (from..to).rev() {
            self.delete_line(n, column, at)?;
        }
        Ok(vec![])
    }

    fn delete_line(&self, n: TreeID, column: bool, at: usize) -> Res<()> {
        let old = self.table(n).ok_or(Error::NoTable)?;
        let mut t = old.clone();
        let a = usize::from(!column);
        let sizes = if column { &mut t.columns } else { &mut t.rows };
        sizes.remove(at);
        for (c, mut cell) in self.cells(n, &old) {
            let (pos, span) = (cell[a], cell[a + 2]);
            if pos == at && span == 1 {
                self.remove(c)?;
                continue;
            }
            if pos > at {
                cell[a] -= 1;
            } else if pos + span > at {
                cell[a + 2] -= 1;
            }
            self.put_cell(c, cell)?;
        }
        self.put_table(n, &t)
    }

    pub(super) fn merge_cells(&self, ids: &[String]) -> Res<Vec<String>> {
        let (n, t) = self.table_of(ids.first().ok_or(Error::NoCells)?)?;
        let cells = self.cells(n, &t);
        let mut chosen = Vec::new();
        for id in ids {
            let c = self.layer(id)?;
            let cell = cells
                .iter()
                .find(|x| x.0 == c)
                .ok_or_else(|| Error::NotACellOfTable { id: id.clone() })?;
            if !chosen.contains(cell) {
                chosen.push(*cell);
            }
        }
        if chosen.len() < 2 {
            return Err(Error::MergeOne);
        }
        let lo = |i: usize| chosen.iter().map(|c| c.1[i]).min().unwrap();
        let hi = |i: usize| chosen.iter().map(|c| c.1[i] + c.1[i + 2]).max().unwrap();
        let rect = [lo(0), lo(1), hi(0) - lo(0), hi(1) - lo(1)];
        let inside = |c: &Cell| {
            c[0] < rect[0] + rect[2]
                && c[0] + c[2] > rect[0]
                && c[1] < rect[1] + rect[3]
                && c[1] + c[3] > rect[1]
        };
        let area: usize = chosen.iter().map(|c| c.1[2] * c.1[3]).sum();
        if area != rect[2] * rect[3] || cells.iter().any(|c| inside(&c.1) && !chosen.contains(c)) {
            return Err(Error::NotARectangle);
        }
        chosen.sort_by_key(|c| (c.1[1], c.1[0]));
        let (keep, _) = chosen[0];
        let text = self.own_text(keep)?;
        for &(c, _) in &chosen[1..] {
            let own = self.own_text(c)?;
            if own.len_utf16() > 0 {
                if !text.is_empty() {
                    text.insert_utf16(text.len_utf16(), "\n")?;
                }
                let mut delta =
                    vec![TextDelta::Retain { retain: text.len_unicode(), attributes: None }];
                delta.extend(own.to_delta());
                text.apply_delta(&delta)?;
            }
            self.remove(c)?;
        }
        self.put_cell(keep, rect)?;
        Ok(vec![keep.to_string()])
    }

    pub(super) fn split_cell(&self, id: String) -> Res<Vec<String>> {
        let (n, t) = self.table_of(&id)?;
        let c = self.layer(&id)?;
        let [x, y, w, h] = self
            .cells(n, &t)
            .into_iter()
            .find(|x| x.0 == c)
            .ok_or_else(|| Error::NotACell { id: id.clone() })?
            .1;
        if w * h == 1 {
            return Err(Error::NotMerged { id });
        }
        self.put_cell(c, [x, y, 1, 1])?;
        for (i, j) in (y..y + h).flat_map(|j| (x..x + w).map(move |i| (i, j))).skip(1) {
            self.new_cell(n, [i, j, 1, 1], c)?;
        }
        Ok(vec![])
    }

    pub(super) fn size_table(&self, id: &str, t: &Table) -> Res<Vec<String>> {
        let (n, old) = self.table_of(id)?;
        if t.columns.len() != old.columns.len() || t.rows.len() != old.rows.len() {
            return Err(Error::TableSizeCount);
        }
        if !t.sound() {
            return Err(Error::TableSizeValue);
        }
        self.put_table(n, t).map(|()| vec![])
    }

    fn row_heights(&self, id: TreeID, t: &Table) -> Res<Vec<f64>> {
        let xs = ends(&t.columns);
        let mut cells = self.cells(id, t);
        cells.sort_by_key(|c| c.1[3]);
        let mut rows = t.rows.clone();
        for (c, [i, j, cw, ch]) in cells {
            if self.story(c) != c || self.next_of(c).is_some() {
                continue;
            }
            let need = self.natural(c, xs[i + cw] - xs[i])?;
            let have: f64 = rows[j..j + ch].iter().sum();
            if need > have {
                rows[j + ch - 1] += need - have;
            }
        }
        Ok(rows)
    }

    pub(super) fn scale_table(&self, id: TreeID, w: f64, h: f64) -> Res<Option<[f64; 2]>> {
        let Some(mut t) = self.table(id) else {
            return Ok(None);
        };
        let rows = self.row_heights(id, &t)?;
        let [sw, sh] = [&t.columns, &rows].map(|v| v.iter().sum::<f64>());
        if w > 0.0 && (w - sw).abs() > 1e-9 {
            widen(&mut t.columns, w);
        }
        if h > 0.0 && sh > 0.0 && (h - sh).abs() > 1e-9 {
            t.rows = rows.iter().map(|r| r * h / sh).collect();
        }
        self.meta(id).insert(TABLE, loro(&t)?)?;
        let rows = self.row_heights(id, &t)?;
        Ok(Some([t.columns, rows].map(|v| v.iter().sum())))
    }

    pub(super) fn table_width(&self, id: TreeID, w: f64) -> Res<f64> {
        let Some(mut t) = self.table(id) else {
            return Ok(w);
        };
        if (t.columns.iter().sum::<f64>() - w).abs() > 1e-9 {
            widen(&mut t.columns, w);
            self.meta(id).insert(TABLE, loro(&t)?)?;
        }
        Ok(t.columns.iter().sum())
    }

    pub(super) fn lay_out_table(&self, id: TreeID, t: &Table) -> Res<()> {
        let [x, y, ..] = self.bounds(id);
        let (xs, ys) = (ends(&t.columns), ends(&self.row_heights(id, t)?));
        let apart = |a: [f64; 4], b: [f64; 4]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-9);
        let frame = [x, y, xs[xs.len() - 1], ys[ys.len() - 1]];
        if apart(frame, self.bounds(id)) {
            self.set_frame(id, frame)?;
        }
        for (c, [i, j, cw, ch]) in self.cells(id, t) {
            let f = [x + xs[i], y + ys[j], xs[i + cw] - xs[i], ys[j + ch] - ys[j]];
            if apart(f, self.bounds(c)) {
                self.set_frame(c, f)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::draw::address;
    use super::super::tests::*;
    use super::*;

    fn grid(d: &Doc, id: &str) -> Vec<(Cell, [f64; 4], String)> {
        let n = d.node(id).unwrap();
        let t = d.table(n).unwrap();
        let mut out: Vec<_> = d
            .cells(n, &t)
            .into_iter()
            .map(|(c, cell)| (cell, d.bounds(c), d.own_text(c).unwrap().to_string()))
            .collect();
        out.sort_by_key(|c| (c.0[1], c.0[0]));
        out
    }

    fn cell(d: &Doc, id: &str, at: [usize; 2]) -> String {
        let n = d.node(id).unwrap();
        let t = d.table(n).unwrap();
        let (c, _) = d.cells(n, &t).into_iter().find(|c| c.1[..2] == at).unwrap();
        c.to_string()
    }

    #[test]
    fn a_table_given_the_size_it_has_takes_no_undo_step() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Table, [0.0, 0.0, 200.0, 60.0]);
        let n = d.node(&t).unwrap();
        set_frame(&mut d, &t, [12.0, 12.0, 12.0, 12.0]);
        let (steps, was) = (d.undo.undo_count(), d.bounds(n));
        for [w, h] in [[12.0, 12.0], [0.0, 12.0], [was[2], was[3]]] {
            set_frame(&mut d, &t, [12.0, 12.0, w, h]);
            assert_eq!((d.undo.undo_count(), d.bounds(n)), (steps, was), "{w} {h}");
        }
    }

    #[test]
    fn cells_stay_in_their_table() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Table, [0.0, 0.0, 90.0, 60.0]);
        let r = create(&mut d, &p, NewKind::Rect, [0.0, 100.0, 10.0, 10.0]);
        let text = fixed_text(&mut d, &p, [0.0, 200.0, 100.0, 100.0]);
        let a = cell(&d, &t, [0, 0]);
        let was = grid(&d, &t);
        let ids = || vec![a.clone(), r.clone()];
        for cmd in [
            Command::Delete { ids: ids() },
            Command::Group { ids: ids(), frame: false },
            Command::Group { ids: ids(), frame: true },
            Command::Mask { ids: ids() },
            Command::AutoLayout { ids: ids() },
            Command::Order { ids: ids(), to: Order::Front },
            Command::Move { ids: ids(), parent: p.clone(), index: 0 },
            Command::Duplicate { ids: ids(), by: None },
            Command::Flatten { id: a.clone() },
            Command::Anchor { id: a.clone(), text, at: 0 },
        ] {
            assert_eq!(d.apply(cmd).err(), Some(Error::Cell { id: a.clone() }));
        }
        for prop in ["w", "h"] {
            let (c, _) = collection(&mut d, prop);
            let v = variable(&mut d, &c, prop, Value::Number(500.0)).unwrap();
            let not = Error::NotBindable { prop: prop.into() };
            assert_eq!(bind(&mut d, &a, prop, Some(&v)).err(), Some(not));
        }
        let (c, _) = collection(&mut d, "Table");
        let v = variable(&mut d, &c, "Height", Value::Number(500.0)).unwrap();
        let not = Error::NotBindable { prop: "h".into() };
        assert_eq!(bind(&mut d, &t, "h", Some(&v)).err(), Some(not));
        let moved = Command::Move { ids: vec![r], parent: t.clone(), index: 0 };
        assert_eq!(d.apply(moved).err(), Some(Error::NotAContainer));
        let hug = Sizing { horizontal: Size::Hug, vertical: Size::Hug };
        set(&mut d, &a, Props { sizing: Some(hug), ..Props::default() });
        assert_eq!(grid(&d, &t), was);
    }

    #[test]
    fn cells_leave_a_table_as_plain_texts() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Table, [0.0, 0.0, 90.0, 60.0]);
        let a = cell(&d, &t, [0, 0]);
        d.apply(Command::Copy { ids: vec![a.clone()] }).unwrap();
        for above in [vec![], vec![a]] {
            let paste = Command::Paste { above, page: None, at: None, into: None };
            let copy = d.apply(paste).unwrap().remove(0);
            assert!(page(&d).children.iter().any(|n| n.id == copy && n.cell.is_none()));
        }
        assert_eq!(grid(&d, &t).len(), 9);
        let out = d.apply(Command::Ungroup { ids: vec![t] }).unwrap();
        assert_eq!(out.len(), 9);
        assert!(page(&d).children.iter().all(|n| n.cell.is_none()));
    }

    #[test]
    fn a_layer_anchored_in_a_lower_row_follows_its_cell_when_a_row_above_grows() {
        let (mut d, p) = empty();
        let id = create(&mut d, &p, NewKind::Table, [10.0, 10.0, 300.0, 90.0]);
        let (top, below) = (cell(&d, &id, [0, 0]), cell(&d, &id, [0, 1]));
        set_text(&mut d, &below, "ab");
        let r = create(&mut d, &p, NewKind::Rect, [200.0, 200.0, 4.0, 4.0]);
        d.apply(Command::Anchor { id: r.clone(), text: below.clone(), at: 1 }).unwrap();
        let y = |d: &Doc, n: &str| d.bounds(d.node(n).unwrap())[1];
        let (cell_y, rect_y) = (y(&d, &below), y(&d, &r));
        edit(&mut d, &top, [0, 0], "\n").unwrap();
        let grown = y(&d, &below) - cell_y;
        assert!(grown > 0.0, "{grown}");
        assert!(close(y(&d, &r) - rect_y, grown), "{} {grown}", y(&d, &r) - rect_y);
    }

    #[test]
    fn rows_are_deleted_together_and_one_always_stays() {
        let (mut d, p) = empty();
        let id = create(&mut d, &p, NewKind::Table, [10.0, 10.0, 300.0, 90.0]);
        let rows = grid(&d, &id).iter().map(|g| g.0[1]).max().unwrap() + 1;
        let delete = |d: &mut Doc, range| {
            d.apply(Command::TableDelete { id: id.clone(), column: false, range })
        };
        assert_eq!(delete(&mut d, [0, rows]).err(), Some(Error::TableKeepsOne));
        assert_eq!(delete(&mut d, [1, rows + 1]).err(), Some(Error::IndexOutsideTable));
        assert_eq!(delete(&mut d, [1, 1]).err(), Some(Error::IndexOutsideTable));
        let before = grid(&d, &id).len();
        delete(&mut d, [1, rows]).unwrap();
        assert_eq!(grid(&d, &id).len(), before / rows);
        d.apply(Command::Undo).unwrap();
        assert_eq!(grid(&d, &id).len(), before);
        let last = cell(&d, &id, [0, rows - 1]);
        let range = [1, rows];
        d.apply(Command::TableDelete { id: last, column: false, range }).unwrap();
        assert_eq!(grid(&d, &id).len(), before / rows);
    }

    #[test]
    fn a_cell_that_would_wrap_keeps_its_height_wherever_its_table_puts_it() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Table, [0.0, 0.0, 90.0, 60.0]);
        let above = create(&mut d, &p, NewKind::Rect, [0.0, 20.0, 60.0, 30.0]);
        set(&mut d, &above, Props { wrap: Some(Wrap::Around), ..Props::default() });
        let a = cell(&d, &t, [1, 1]);
        set_text(&mut d, &a, "Hallo Welt Hallo Welt");
        set(&mut d, &a, Props { wrap: Some(Wrap::Around), ..Props::default() });
        d.apply(Command::SizeTable {
            id: t.clone(),
            columns: vec![34.0, 62.0, 58.0],
            rows: vec![92.0, 12.0, 76.0],
        })
        .unwrap();
        assert_eq!(grid(&Doc::load(&d.save()).unwrap(), &t), grid(&d, &t));
    }

    #[test]
    fn a_cell_is_merged_behind_emoji() {
        let (mut d, p) = empty();
        let id = create(&mut d, &p, NewKind::Table, [10.0, 10.0, 300.0, 90.0]);
        let ids = vec![cell(&d, &id, [0, 0]), cell(&d, &id, [1, 0])];
        set_text(&mut d, &ids[0], "😀😁");
        set_text(&mut d, &ids[1], "b");
        d.apply(Command::MergeCells { ids }).unwrap();
        assert_eq!(grid(&d, &id)[0].2, "😀😁\nb");
    }

    #[test]
    fn a_table_grows_its_rows_to_their_text_and_inserts_deletes_merges_and_splits() {
        let (mut d, p) = empty();
        let id = create(&mut d, &p, NewKind::Table, [10.0, 10.0, 300.0, 90.0]);
        let g = grid(&d, &id);
        assert_eq!(g.len(), 9);
        assert_eq!(g[4].0, [1, 1, 1, 1]);
        let names: Vec<_> =
            children(&page(&d).children[0]).iter().map(|c| c.name.clone()).collect();
        assert!(
            ["A1", "B1", "C1", "A2", "B2", "C2", "A3", "B3", "C3"]
                .iter()
                .all(|n| names.contains(&n.to_string())),
            "{names:?}"
        );
        assert_eq!(address(27, 9), "AB10");
        assert_eq!(g[4].1, [110.0, 40.0, 100.0, 30.0]);

        let a = cell(&d, &id, [0, 0]);
        set_text(&mut d, &a, "one\ntwo\nthree");
        let g = grid(&d, &id);
        let h = g[0].1[3];
        assert!(h > 40.0, "{h}");
        assert_eq!(g[1].1[3], h);
        assert_eq!(g[3].1[1], 10.0 + h);
        assert_eq!(d.bounds(d.node(&id).unwrap())[3], h + 60.0);

        let insert =
            |d: &mut Doc, column, at| d.apply(Command::TableInsert { id: a.clone(), column, at });
        insert(&mut d, false, 1).unwrap();
        insert(&mut d, true, 3).unwrap();
        let g = grid(&d, &id);
        assert_eq!(g.len(), 16);
        assert_eq!(d.bounds(d.node(&id).unwrap())[2], 400.0);
        assert!(g.iter().all(|c| c.1[2] == 100.0 && c.0[2..] == [1, 1]));
        let n = d.node(&id).unwrap();
        let order: Vec<_> =
            (d.cells(n, &d.table(n).unwrap()).into_iter()).map(|(_, c)| (c[1], c[0])).collect();
        assert!(order.is_sorted(), "{order:?}");
        assert_eq!(insert(&mut d, false, 9).err(), Some(Error::IndexOutsideTable));

        let b = cell(&d, &id, [1, 1]);
        let c = cell(&d, &id, [1, 2]);
        let e = cell(&d, &id, [2, 1]);
        set_text(&mut d, &c, "below");
        let merge = |d: &mut Doc, ids: &[&String]| {
            d.apply(Command::MergeCells { ids: ids.iter().map(|s| (*s).clone()).collect() })
        };
        assert_eq!(merge(&mut d, &[&b, &e, &c]).err(), Some(Error::NotARectangle));
        assert_eq!(merge(&mut d, &[&b]).err(), Some(Error::MergeOne));
        merge(&mut d, &[&c, &b]).unwrap();
        let at = |d: &Doc| grid(d, &id).into_iter().find(|g| g.0[..2] == [1, 1]).unwrap();
        assert_eq!((at(&d).0, at(&d).2), ([1, 1, 1, 2], "below".into()));
        assert_eq!(grid(&d, &id).len(), 15);
        insert(&mut d, false, 2).unwrap();
        assert_eq!(at(&d).0, [1, 1, 1, 3]);
        assert_eq!(grid(&d, &id).len(), 18);
        let delete = |d: &mut Doc, column, at: usize| {
            d.apply(Command::TableDelete { id: id.clone(), column, range: [at, at + 1] })
        };
        delete(&mut d, false, 2).unwrap();
        assert_eq!(grid(&d, &id).len(), 15);
        d.apply(Command::SplitCell { id: b.clone() }).unwrap();
        assert_eq!(
            d.apply(Command::SplitCell { id: b.clone() }).err(),
            Some(Error::NotMerged { id: b.clone() })
        );
        assert_eq!(grid(&d, &id).len(), 16);

        delete(&mut d, true, 0).unwrap();
        let g = grid(&d, &id);
        assert_eq!(g.len(), 12);
        assert_eq!(g[0].1[0], 10.0);
        assert_eq!(d.node(&a).err(), Some(Error::NotFound { what: "node", id: a.clone() }));

        set_frame(&mut d, &id, [10.0, 10.0, 600.0, 200.0]);
        let g = grid(&d, &id);
        assert!(g.iter().all(|c| close(c.1[2], 200.0)), "{g:?}");
        assert!(close(d.bounds(d.node(&id).unwrap())[3], 200.0));
        let size = |d: &mut Doc, columns: Vec<f64>| {
            d.apply(Command::SizeTable { id: id.clone(), columns, rows: vec![10.0; 4] })
        };
        size(&mut d, vec![50.0, 150.0, 100.0]).unwrap();
        assert!(close(grid(&d, &id)[1].1[2], 150.0));
        assert_eq!(size(&mut d, vec![50.0]).err(), Some(Error::TableSizeCount));
        assert_eq!(size(&mut d, vec![50.0, 0.0, 1.0]).err(), Some(Error::TableSizeValue));
        for _ in 0..11 {
            d.apply(Command::Undo).unwrap();
        }
        assert_eq!(grid(&d, &id).len(), 9);
    }

    #[test]
    fn cells_stroke_their_edges_not_their_glyphs() {
        let (mut d, p) = empty();
        let id = create(&mut d, &p, NewKind::Table, [10.0, 10.0, 300.0, 90.0]);
        let a = cell(&d, &id, [0, 0]);
        set_text(&mut d, &a, "text");
        let strokes: Vec<_> = page_ops(&d)
            .into_iter()
            .filter_map(|o| match o {
                Op::StrokePath { path, .. } => Some(path),
                _ => None,
            })
            .collect();
        assert_eq!(strokes.len(), 9);
        assert!(strokes.contains(&rect(10.0, 10.0, 100.0, 30.0)), "{strokes:?}");
    }
}
