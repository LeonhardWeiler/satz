use super::*;

pub(super) fn map_colors(v: &mut serde_json::Value, f: &impl Fn(&Color) -> Option<Color>) -> bool {
    match v {
        serde_json::Value::Object(o) => o.iter_mut().fold(false, |d, (k, v)| {
            let mapped = match serde_json::from_value::<Color>(v.clone()) {
                Ok(c) if k == "color" || k == "fill" || k == "shading" => f(&c),
                _ => None,
            };
            match mapped {
                Some(c) => *v = serde_json::to_value(c).unwrap(),
                None => return map_colors(v, f) | d,
            }
            true
        }),
        serde_json::Value::Array(a) => a.iter_mut().fold(false, |d, v| map_colors(v, f) | d),
        _ => false,
    }
}

pub(super) fn check_value(v: &Value) -> Res<()> {
    match v {
        Value::Color(Color::Variable { .. }) => Err(Error::VariableInVariable),
        Value::Color(c) => c.check(),
        Value::Number(n) if !n.is_finite() => Err(Error::NotFinite),
        Value::Number(_) | Value::Font(_) | Value::Boolean(_) => Ok(()),
    }
}

fn json(v: &impl Serialize) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

impl Doc {
    pub(super) fn active_modes(&self, id: TreeID) -> Modes {
        let mut chain = vec![id];
        while let Some(p) = self.tree.parent(*chain.last().unwrap()).and_then(parent_node) {
            chain.push(p);
        }
        let mut modes = Modes::new();
        for n in chain.into_iter().rev() {
            modes.extend(self.modes(n));
        }
        modes
    }

    pub(super) fn settle(&self, id: TreeID, inherited: &Modes, palette: &Palette) -> Res<()> {
        let mut modes = inherited.clone();
        modes.extend(self.modes(id));
        let scope = Scope { palette, modes: &modes };
        let bindings = self.bindings(id);
        let m = self.meta(id);
        let old = if bindings.is_empty() { [0.0; 4] } else { self.bounds(id) };
        let mut frame = old;
        for (prop, var) in bindings {
            let v = match scope.value(&var) {
                Some(&Value::Number(v)) => v,
                Some(Value::Font(f)) if prop == "font" => {
                    let f = loro(f)?;
                    if value(&m, "font").as_ref() != Some(&f) {
                        m.insert("font", f)?;
                    }
                    continue;
                }
                _ => continue,
            };
            let scale = BINDABLE.iter().find(|b| b.0 == prop).map_or(1.0, |b| b.1);
            let v = match prop.as_str() {
                "opacity" => (v * scale).clamp(0.0, 1.0),
                "size" => (v * scale).clamp(0.1, MAX_TEXT),
                _ => (v * scale).clamp(0.0, MAX_LENGTH),
            };
            match prop.as_str() {
                "w" | "h" if !self.layout(id).sizing.fixed(&prop) => {}
                "w" => frame[2] = self.table_width(id, v)?,
                "h" if self.table(id).is_none() => frame[3] = v,
                "h" => {}
                _ if num(&m, &prop) != v => {
                    m.insert(&prop, v)?;
                }
                _ => {}
            }
        }
        if frame != old {
            self.set_frame(id, frame)?;
        }
        for c in self.children(id) {
            self.settle(c, &modes, palette)?;
        }
        Ok(())
    }

    pub(super) fn known(&self, v: &serde_json::Value) -> Res<()> {
        match v {
            serde_json::Value::Object(m) => {
                if let Some(s) = m.get("swatch").and_then(|s| s.as_str()) {
                    self.swatch(s)?;
                }
                if let Some(v) = m.get("variable").and_then(|v| v.as_str()) {
                    self.find::<Variable>("variables", v)?;
                }
                m.values().try_for_each(|v| self.known(v))
            }
            serde_json::Value::Array(a) => a.iter().try_for_each(|v| self.known(v)),
            _ => Ok(()),
        }
    }

    pub(super) fn each(&self, mut f: impl FnMut(TreeID, &Modes) -> Res<()>) -> Res<()> {
        let mut stack: Vec<_> = self.tree.roots().into_iter().map(|r| (r, Modes::new())).collect();
        while let Some((id, mut modes)) = stack.pop() {
            modes.extend(self.modes(id));
            f(id, &modes)?;
            stack.extend(self.children(id).into_iter().map(|c| (c, modes.clone())));
        }
        Ok(())
    }

    pub(super) fn recolor(&self, f: impl Fn(&Color, &Scope) -> Option<Color>) -> Res<()> {
        let palette = self.palette();
        self.each(|id, modes| {
            let s = Scope { palette: &palette, modes };
            let m = self.meta(id);
            for key in ["fills", "strokes", "effects", "fill", "shading", "columnRule"] {
                let Some(v) = value(&m, key) else { continue };
                let mut v = serde_json::json!({ key: v });
                if map_colors(&mut v, &|c| f(c, &s)) {
                    m.insert(key, loro(&v[key])?)?;
                }
            }
            let Ok(t) = self.own_text(id) else {
                return Ok(());
            };
            let mut at = 0;
            for d in t.to_delta() {
                let TextDelta::Insert { insert, attributes } = d else {
                    continue;
                };
                let r = at..at + insert.encode_utf16().count();
                at = r.end;
                for key in ["fill", "shading"] {
                    let Some(v) = attributes.as_ref().and_then(|a| a.get(key).cloned()) else {
                        continue;
                    };
                    let mut v = serde_json::json!({ key: v });
                    if map_colors(&mut v, &|c| f(c, &s)) {
                        t.mark_utf16(r.clone(), key, loro(&v[key])?)?;
                    }
                }
            }
            Ok(())
        })
    }

    pub(super) fn convert(&self, mode: ColorMode) -> Res<()> {
        self.recolor(|c, _| c.convert(mode))?;
        for name in ["swatches", "variables", "textStyles"] {
            let all: Vec<serde_json::Value> = self.list(name);
            for (i, mut v) in all.into_iter().enumerate() {
                if v["spot"] != true && map_colors(&mut v, &|c| c.convert(mode)) {
                    self.put(name, Some(i), v)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn delete_variable(&self, id: &str) -> Res<()> {
        let (i, _) = self.find::<Variable>("variables", id)?;
        self.recolor(|c, s| {
            matches!(c, Color::Variable { variable, .. } if variable == id).then(|| c.bind(s))
        })?;
        self.each(|n, _| {
            let bindings = self.bindings(n);
            self.unbind(n, |p| bindings[p] == id)
        })?;
        let palette = self.palette();
        let first = Scope { palette: &palette, modes: &Modes::new() };
        for (j, s) in palette.text_styles.iter().enumerate() {
            if !s.bindings.values().any(|v| v == id) {
                continue;
            }
            let mut v = serde_json::to_value(s)?;
            v.as_object_mut().unwrap().extend(s.values(&first));
            let mut s: TextStyle = serde_json::from_value(v)?;
            s.bindings.retain(|_, v| v != id);
            self.put("textStyles", Some(j), s)?;
        }
        self.doc.get_list("variables").delete(i, 1).map_err(err)
    }

    pub(super) fn forget_modes(&self, f: impl Fn(&str, &str) -> bool) -> Res<()> {
        self.each(|n, _| {
            let mut modes = self.modes(n);
            let len = modes.len();
            modes.retain(|c, m| !f(c, m));
            if modes.len() < len {
                self.meta(n).insert(MODES, loro(modes)?)?;
            }
            Ok(())
        })
    }

    pub(super) fn bindings(&self, id: TreeID) -> BTreeMap<String, String> {
        self.json(id, BINDINGS)
    }

    pub(super) fn unbind(&self, id: TreeID, drop: impl Fn(&str) -> bool) -> Res<()> {
        let mut bindings = self.bindings(id);
        let n = bindings.len();
        bindings.retain(|p, _| !drop(p));
        if bindings.len() < n {
            self.meta(id).insert(BINDINGS, loro(bindings)?)?;
        }
        Ok(())
    }

    pub(super) fn swatches(&self) -> Vec<Swatch> {
        self.list("swatches")
    }

    pub(super) fn repaint(&self, new: &Palette) {
        let Some(old) = self.painted.borrow().clone() else {
            return;
        };
        let mut changed = self.changed.lock().unwrap();
        let Some(nodes) = changed.as_mut().filter(|_| *old != *new) else {
            return;
        };
        if old.collections != new.collections {
            *changed = None;
            return;
        }
        let entries = |p: &Palette| -> HashMap<String, String> {
            (p.swatches.iter().map(|s| (s.id.clone(), json(s))))
                .chain(p.variables.iter().map(|v| (v.id.clone(), json(v))))
                .chain(p.text_styles.iter().map(|t| (t.id.clone(), json(t))))
                .collect()
        };
        let (old, new) = (entries(&old), entries(new));
        let quote = |i: &String| format!("\"{i}\"");
        let mut ids: Vec<String> = (old.keys().chain(new.keys()))
            .filter(|i| old.get(*i) != new.get(*i))
            .map(quote)
            .collect();
        loop {
            let more: Vec<String> = (new.iter())
                .filter(|(i, e)| !ids.contains(&quote(i)) && ids.iter().any(|x| e.contains(x)))
                .map(|(i, _)| quote(i))
                .collect();
            if more.is_empty() {
                break;
            }
            ids.extend(more);
        }
        for n in self.tree.nodes() {
            let m = self.meta(n);
            let mut s = json(&m.get_deep_value());
            if let Some(t) = container(&m, "text").and_then(|c| c.into_text().ok()) {
                s += &json(&t.get_richtext_value());
            }
            if ids.iter().any(|i| s.contains(i)) {
                nodes.insert(n);
            }
        }
    }

    pub(super) fn palette(&self) -> Rc<Palette> {
        if let Some(p) = self.palette.borrow().clone() {
            return p;
        }
        Rc::new(Palette {
            swatches: self.swatches(),
            collections: self.list("collections"),
            variables: self.list("variables"),
            text_styles: self.list("textStyles"),
        })
    }

    pub(super) fn variables(&self, collection: &str) -> impl Iterator<Item = (usize, Variable)> {
        let all: Vec<Variable> = self.list("variables");
        let collection = collection.to_string();
        all.into_iter().enumerate().filter(move |(_, v)| v.collection == collection)
    }

    pub(super) fn modes(&self, id: TreeID) -> Modes {
        self.json(id, MODES)
    }

    pub(super) fn new_id(&self) -> String {
        format!("{}@{}", self.doc.len_ops(), self.doc.peer_id())
    }

    pub(super) fn check_swatch(&self, swatch: &Swatch) -> Res<()> {
        swatch.check()?;
        if self.swatches().iter().any(|s| s.id != swatch.id && s.name == swatch.name) {
            return Err(Error::SwatchExists { name: swatch.name.clone() });
        }
        Ok(())
    }

    pub(super) fn swatch(&self, id: &str) -> Res<(usize, Swatch)> {
        self.find("swatches", id)
    }

    pub(super) fn add_swatch(&self, name: String, color: Color, spot: bool) -> Res<Vec<String>> {
        let id = self.new_id();
        let swatch = Swatch { id: id.clone(), name, color, spot };
        self.check_swatch(&swatch)?;
        self.put("swatches", None, swatch)?;
        Ok(vec![id])
    }

    pub(super) fn set_swatch(
        &self,
        id: &str,
        name: Option<String>,
        color: Option<Color>,
        spot: Option<bool>,
    ) -> Res<Vec<String>> {
        let (i, mut swatch) = self.swatch(id)?;
        swatch.name = name.unwrap_or(swatch.name);
        swatch.color = color.unwrap_or(swatch.color);
        swatch.spot = spot.unwrap_or(swatch.spot);
        self.check_swatch(&swatch)?;
        self.put("swatches", Some(i), swatch)?;
        Ok(vec![])
    }

    pub(super) fn delete_swatch(&self, id: &str) -> Res<Vec<String>> {
        let (i, _) = self.swatch(id)?;
        let used = |c: &Color| matches!(c, Color::Swatch { swatch, .. } if *swatch == id);
        self.recolor(|c, s| used(c).then(|| c.resolve(s)))?;
        let palette = self.palette();
        let scope = Scope { palette: &palette, modes: &Modes::new() };
        for (j, mut v) in palette.variables.iter().cloned().enumerate() {
            let mut changed = false;
            for value in v.values.values_mut() {
                if let Value::Color(c) = value
                    && used(c)
                {
                    *c = c.resolve(&scope);
                    changed = true;
                }
            }
            if changed {
                self.put("variables", Some(j), v)?;
            }
        }
        self.doc.get_list("swatches").delete(i, 1)?;
        Ok(vec![])
    }

    pub(super) fn set_collection(&self, id: &str, name: String) -> Res<Vec<String>> {
        let (i, mut c) = self.find::<Collection>("collections", id)?;
        c.name = name;
        self.put("collections", Some(i), c)?;
        Ok(vec![])
    }

    pub(super) fn delete_collection(&self, id: &str) -> Res<Vec<String>> {
        let (i, _) = self.find::<Collection>("collections", id)?;
        for (_, v) in self.variables(id).collect::<Vec<_>>() {
            self.delete_variable(&v.id)?;
        }
        self.forget_modes(|c, _| c == id)?;
        self.doc.get_list("collections").delete(i, 1)?;
        Ok(vec![])
    }

    pub(super) fn set_mode(&self, collection: &str, id: &str, name: String) -> Res<Vec<String>> {
        let (i, mut c) = self.find::<Collection>("collections", collection)?;
        let m = c
            .modes
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or_else(|| Error::NotFound { what: "mode", id: id.to_string() })?;
        m.name = name;
        self.put("collections", Some(i), c)?;
        Ok(vec![])
    }

    pub(super) fn delete_mode(&self, collection: &str, id: String) -> Res<Vec<String>> {
        let (i, mut c) = self.find::<Collection>("collections", collection)?;
        if !c.modes.iter().any(|m| m.id == id) {
            return Err(Error::NotFound { what: "mode", id });
        }
        if c.modes.len() == 1 {
            return Err(Error::LastMode);
        }
        c.modes.retain(|m| m.id != id);
        self.put("collections", Some(i), c)?;
        for (j, mut v) in self.variables(collection).collect::<Vec<_>>() {
            v.values.remove(&id);
            self.put("variables", Some(j), v)?;
        }
        self.forget_modes(|c, m| c == collection && m == id)?;
        Ok(vec![])
    }

    pub(super) fn add_collection(&self, name: String) -> Res<Vec<String>> {
        let id = self.new_id();
        let mode = format!("{id}.0");
        self.put(
            "collections",
            None,
            Collection {
                id: id.clone(),
                name,
                modes: vec![Mode { id: mode.clone(), name: "Mode 1".into() }],
            },
        )?;
        Ok(vec![id, mode])
    }

    pub(super) fn add_mode(&self, collection: &str, name: String) -> Res<Vec<String>> {
        let (i, mut c) = self.find::<Collection>("collections", collection)?;
        let id = self.new_id();
        let first = c.modes[0].id.clone();
        c.modes.push(Mode { id: id.clone(), name });
        self.put("collections", Some(i), c)?;
        for (i, mut v) in self.variables(collection) {
            if let Some(value) = v.values.get(&first).cloned() {
                v.values.insert(id.clone(), value);
                self.put("variables", Some(i), v)?;
            }
        }
        Ok(vec![id])
    }

    pub(super) fn add_variable(
        &self,
        collection: Option<String>,
        name: String,
        value: &Value,
    ) -> Res<Vec<String>> {
        check_value(value)?;
        self.known(&serde_json::to_value(value)?)?;
        let collection = match collection {
            Some(c) => Some(self.find::<Collection>("collections", &c)?.1),
            None => self.list::<Collection>("collections").into_iter().next(),
        };
        if let Some(c) = &collection
            && self.variables(&c.id).any(|(_, v)| v.name == name)
        {
            return Err(Error::VariableExists { name });
        }
        let c = if let Some(c) = collection {
            c
        } else {
            let id = self.add_collection("Variables".into())?.remove(0);
            self.find::<Collection>("collections", &id)?.1
        };
        let id = self.new_id();
        let values = c.modes.into_iter().map(|m| (m.id, value.clone()));
        self.put(
            "variables",
            None,
            Variable { id: id.clone(), collection: c.id, name, values: values.collect() },
        )?;
        Ok(vec![id])
    }

    pub(super) fn duplicate_variable(&self, id: &str) -> Res<Vec<String>> {
        let (_, v) = self.find::<Variable>("variables", id)?;
        let base = v.name.trim_end_matches(|c: char| c.is_ascii_digit());
        let base = base.strip_suffix(' ').unwrap_or(&v.name);
        let name = self.variable_name(Name::Next { next: base.into() });
        let id = self.new_id();
        self.put("variables", None, Variable { id: id.clone(), name, ..v })?;
        Ok(vec![id])
    }

    pub(super) fn set_variable(
        &self,
        id: &str,
        name: Option<String>,
        mode: Option<String>,
        value: Option<Value>,
    ) -> Res<Vec<String>> {
        let (i, mut v) = self.find::<Variable>("variables", id)?;
        if let Some(name) = name {
            if self.variables(&v.collection).any(|(_, o)| o.id != id && o.name == name) {
                return Err(Error::VariableExists { name });
            }
            v.name = name;
        }
        if let Some(value) = value {
            let (_, c) = self.find::<Collection>("collections", &v.collection)?;
            let mode = mode.unwrap_or_else(|| c.modes[0].id.clone());
            let old = v
                .values
                .get(&mode)
                .ok_or_else(|| Error::NotFound { what: "mode", id: mode.clone() })?;
            check_value(&value)?;
            self.known(&serde_json::to_value(&value)?)?;
            if !old.same_kind(&value) {
                return Err(Error::VariableType);
            }
            v.values.insert(mode, value);
        }
        self.put("variables", Some(i), v)?;
        Ok(vec![])
    }

    pub(super) fn bind(
        &self,
        id: &str,
        prop: String,
        variable: Option<String>,
    ) -> Res<Vec<String>> {
        if let Some(v) = &variable {
            let (_, var) = self.find::<Variable>("variables", v)?;
            let font = prop == "font";
            if !var.values.values().all(|v| {
                matches!(v, Value::Font(_)) == font
                    && matches!(v, Value::Number(_) | Value::Font(_))
            }) {
                return Err(Error::BindType);
            }
        }
        if let Ok((i, mut s)) = self.find::<TextStyle>("textStyles", id) {
            let own = serde_json::to_value(&s.attrs)?;
            if !STYLED.contains(&prop.as_str()) || prop != "font" && !own[&prop].is_f64() {
                return Err(Error::NotBindable { prop });
            }
            match variable {
                Some(v) => s.bindings.insert(prop, v),
                None => s.bindings.remove(&prop),
            };
            self.put("textStyles", Some(i), s)?;
            return Ok(vec![]);
        }
        let n = self.node(id)?;
        let story = prop == "size" || prop == "font";
        let n = if story { self.story(n) } else { n };
        let sized = match prop.as_str() {
            "w" => self.is_cell(n),
            "h" => self.is_cell(n) || self.table(n).is_some(),
            _ => false,
        };
        if !BINDABLE.iter().any(|b| b.0 == prop) || sized && variable.is_some() {
            return Err(Error::NotBindable { prop });
        }
        if story && variable.is_some() {
            let t = self.text(n)?;
            if prop == "size" {
                self.detach(n, None, |_| true)?;
            }
            if t.len_utf16() > 0 {
                t.unmark_utf16(0..t.len_utf16(), &prop)?;
            }
        }
        if variable.is_some() {
            self.fix_size(n, [prop == "w", prop == "h"])?;
        }
        let mut bindings = self.bindings(n);
        match variable {
            Some(v) => bindings.insert(prop, v),
            None if bindings.remove(&prop).is_none() => return Ok(vec![]),
            None => None,
        };
        self.meta(n).insert(BINDINGS, loro(bindings)?)?;
        Ok(vec![])
    }

    pub(super) fn use_mode(
        &self,
        id: &str,
        collection: String,
        mode: Option<String>,
    ) -> Res<Vec<String>> {
        let n = self.node(id)?;
        let (_, c) = self.find::<Collection>("collections", &collection)?;
        let mut modes = self.modes(n);
        match mode {
            Some(m) if c.modes.iter().any(|x| x.id == m) => modes.insert(collection, m),
            Some(m) => {
                return Err(Error::NotFound { what: "mode", id: m });
            }
            None if modes.remove(&collection).is_none() => return Ok(vec![]),
            None => None,
        };
        self.meta(n).insert(MODES, loro(modes)?)?;
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::tests::*;

    #[test]
    fn concurrent_edits_to_a_variable_merge_field_by_field() {
        let (mut d, _) = empty();
        let (c, light) = collection(&mut d, "Theme");
        let v = variable(&mut d, &c, "Gap", Value::Number(4.0)).unwrap();
        let mut a = Doc::load(&d.save()).unwrap();
        let mut b = Doc::load(&d.save()).unwrap();
        a.apply(Command::SetVariable {
            id: v.clone(),
            name: Some("Space".into()),
            mode: None,
            value: None,
        })
        .unwrap();
        set_value(&mut b, &v, &light, Value::Number(8.0)).unwrap();
        a.sync(&b.doc.export(ExportMode::all_updates()).unwrap()).unwrap();
        let m = Doc::load(&a.save()).unwrap().snapshot();
        let var = &m.palette.variables[0];
        assert_eq!((var.name.as_str(), &var.values[&light]), ("Space", &Value::Number(8.0)));
    }

    #[test]
    fn switching_to_cmyk_converts_every_process_color_but_spots_and_undo_restores_them() {
        let mut d = Doc::sample();
        assert_eq!(d.snapshot().color_mode, ColorMode::Rgb);
        let t = text(&mut d, "Hi there");
        let red = Color::Rgb(0xff0000ff);
        let range = TextProps { fill: Some(red.clone()), ..TextProps::default() };
        format(&mut d, &t, Some([0, 2]), range).unwrap();
        let spot = swatch(&mut d, "Spot", process(0.0, 1.0, 0.0, 0.0), true).unwrap();
        let rgb = swatch(&mut d, "Red", red.clone(), false).unwrap();
        let before = d.snapshot();
        cmyk(&mut d);
        let s = d.snapshot();
        assert_eq!((s.color_mode, s.raster_ppi), (ColorMode::Cmyk, 300.0));
        assert_eq!(
            s.pages[0].children[0].style.fills,
            [Fill::solid(Color::Rgb(0xe8452cff).convert(ColorMode::Cmyk).unwrap())]
        );
        let color =
            |id: &str| s.palette.swatches.iter().find(|w| w.id == id).unwrap().color.clone();
        assert_eq!(color(&spot), process(0.0, 1.0, 0.0, 0.0));
        assert_eq!(Some(color(&rgb)), red.convert(ColorMode::Cmyk));
        assert!(!problems(&d).iter().any(|i| i.1 == Problem::Rgb));
        d.apply(Command::Undo).unwrap();
        let s = d.snapshot();
        assert_eq!((&s.pages, &s.palette), (&before.pages, &before.palette));
    }

    #[test]
    fn new_layers_in_a_cmyk_document_get_process_gray_black_and_white() {
        let (mut d, p) = empty();
        cmyk(&mut d);
        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        let t = create(&mut d, &p, NewKind::Text, [0.0; 4]);
        let l = create(&mut d, &p, NewKind::Line, [0.0; 4]);
        let f = create(&mut d, &p, NewKind::Frame, [0.0; 4]);
        let pg = page(&d);
        let style = |id: &str| pg.children.iter().find(|n| n.id == id).unwrap().style.clone();
        assert_eq!(style(&r).fills, [Fill::solid(process(0.0, 0.0, 0.0, 0.15))]);
        assert_eq!(style(&t).fills, [Fill::solid(process(0.0, 0.0, 0.0, 1.0))]);
        assert_eq!(style(&l).strokes, [Fill::solid(process(0.0, 0.0, 0.0, 1.0))]);
        assert_eq!(style(&f).fills, [Fill::solid(process(0.0, 0.0, 0.0, 0.0))]);
    }

    #[test]
    fn cmyk_colors_render_through_the_fogra51_preview() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        let cyan = Color::Cmyk { cmyk: [1.0, 0.0, 0.0, 0.0], alpha: 0.5 };
        set(
            &mut d,
            &r,
            Props {
                fills: Some(vec![Fill::solid(process(0.0, 0.0, 0.0, 0.0)), Fill::solid(cyan)]),
                ..Props::default()
            },
        );
        let colors: Vec<[f32; 4]> = page_ops(&d)
            .into_iter()
            .filter_map(|op| match op {
                Op::FillPath { paint: Paint::Solid { color, .. }, .. } => Some(color),
                _ => None,
            })
            .collect();
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.03);
        assert!(near(colors[0], [1.0; 4]), "{colors:?}");
        assert!(near(colors[1], [0.0, 0.641, 0.896, 0.5]), "{colors:?}");
    }

    #[test]
    fn swatch_names_are_unique() {
        let mut d = Doc::sample();
        let red = swatch(&mut d, "Red", Color::Rgb(0xff0000ff), false).unwrap();
        swatch(&mut d, "Blue", Color::Rgb(0x0000ffff), false).unwrap();
        assert_eq!(
            swatch(&mut d, "Red", process(0.0, 1.0, 1.0, 0.0), true).err(),
            Some(Error::SwatchExists { name: "Red".into() })
        );
        let rename = |name: &str| Command::SetSwatch {
            id: red.clone(),
            name: Some(name.into()),
            color: None,
            spot: None,
        };
        assert_eq!(
            d.apply(rename("Blue")).err(),
            Some(Error::SwatchExists { name: "Blue".into() })
        );
        d.apply(rename("Red")).unwrap();
        let names: Vec<_> =
            d.build_snapshot().palette.swatches.into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["Red", "Blue"]);
    }

    #[test]
    fn swatches_are_added_renamed_and_deleted_with_undo() {
        let mut d = Doc::sample();
        assert_eq!(d.snapshot().palette.swatches, []);
        let id = swatch(&mut d, "Red", Color::Rgb(0xff0000ff), false).unwrap();
        d.apply(Command::SetSwatch {
            id: id.clone(),
            name: Some("Signal".into()),
            color: None,
            spot: None,
        })
        .unwrap();
        assert_eq!(
            d.snapshot().palette.swatches,
            [Swatch {
                id: id.clone(),
                name: "Signal".into(),
                color: Color::Rgb(0xff0000ff),
                spot: false,
            }]
        );
        d.apply(Command::DeleteSwatch { id: id.clone() }).unwrap();
        assert_eq!(d.snapshot().palette.swatches, []);
        d.apply(Command::Undo).unwrap();
        assert_eq!(d.snapshot().palette.swatches[0].id, id);
    }

    #[test]
    fn a_fill_bound_to_a_swatch_follows_the_swatch() {
        let (mut d, p) = empty();
        let id = swatch(&mut d, "Red", Color::Rgb(0xff0000ff), false).unwrap();
        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        set(
            &mut d,
            &r,
            Props { fills: Some(vec![Fill::solid(bound(&id, 1.0))]), ..Props::default() },
        );
        assert_eq!(solid_colors(&d), [[1.0, 0.0, 0.0, 1.0]]);
        d.apply(Command::AddPage { after: Some(p) }).unwrap();
        let before = d.snapshot();
        d.apply(Command::SetSwatch {
            id,
            name: None,
            color: Some(Color::Rgb(0x0000ffff)),
            spot: None,
        })
        .unwrap();
        assert_eq!(solid_colors(&d), [[0.0, 0.0, 1.0, 1.0]]);
        let after = d.snapshot();
        assert!(!Rc::ptr_eq(&before.pages[0], &after.pages[0]));
        assert!(Rc::ptr_eq(&before.pages[1], &after.pages[1]));
    }

    #[test]
    fn spot_swatches_have_a_cmyk_alternate_and_render_their_tint() {
        let (mut d, p) = empty();
        assert_eq!(
            swatch(&mut d, "HKS 57", Color::Rgb(0xff00ffff), true).err(),
            Some(Error::SpotNeedsCmyk)
        );
        let id = swatch(&mut d, "HKS 57", process(0.0, 1.0, 0.0, 0.0), true).unwrap();
        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        set(
            &mut d,
            &r,
            Props {
                fills: Some(vec![Fill::solid(bound(&id, 1.0)), Fill::solid(bound(&id, 0.0))]),
                ..Props::default()
            },
        );
        let c = solid_colors(&d);
        assert!(near_rgba(c[0], [0.907, 0.0, 0.501, 1.0]), "{c:?}");
        assert!(near_rgba(c[1], [1.0; 4]), "{c:?}");
    }

    #[test]
    fn deleting_a_swatch_detaches_what_uses_it() {
        let (mut d, p) = empty();
        let red = swatch(&mut d, "Red", Color::Rgb(0xff0000ff), false).unwrap();
        let spot = swatch(&mut d, "HKS 57", process(0.0, 1.0, 0.0, 0.2), true).unwrap();
        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        set(
            &mut d,
            &r,
            Props {
                fills: Some(vec![Fill::solid(Color::Swatch {
                    swatch: red.clone(),
                    tint: 1.0,
                    alpha: 0.5,
                })]),
                strokes: Some(vec![Fill::solid(bound(&spot, 0.5))]),
                ..Props::default()
            },
        );
        d.apply(Command::DeleteSwatch { id: red }).unwrap();
        d.apply(Command::DeleteSwatch { id: spot }).unwrap();
        let style = &page(&d).children[0].style;
        assert_eq!(style.fills, [Fill::solid(0xff000080)]);
        assert_eq!(
            style.strokes,
            [Fill::solid(Color::Cmyk { cmyk: [0.0, 0.5, 0.0, 0.1], alpha: 1.0 })]
        );
    }

    #[test]
    fn colors_out_of_range_are_rejected() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        let fill = |c| Props { fills: Some(vec![Fill::solid(c)]), ..Props::default() };
        let set = |d: &mut Doc, props| d.apply(Command::Set { id: r.clone(), props });
        assert_eq!(set(&mut d, fill(process(0.0, 1.5, 0.0, 0.0))).err(), Some(Error::ColorRange));
        assert_eq!(set(&mut d, fill(bound("x", -0.5))).err(), Some(Error::ColorRange));
        assert_eq!(
            swatch(&mut d, "X", process(0.0, 0.0, 0.0, 2.0), false).err(),
            Some(Error::ColorRange)
        );
        assert!(set(&mut d, fill(process(0.0, 1.0, 0.0, 0.0))).is_ok());
    }

    #[test]
    fn a_swatch_or_variable_that_does_not_exist_is_rejected_everywhere() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0; 4]);
        let s = style(&mut d, "Body", 11.0);
        let (c, mode) = collection(&mut d, "Theme");
        let v = variable(&mut d, &c, "Bg", Value::Color(0xff0000ffu32.into())).unwrap();
        for (what, color) in [("swatch", bound("x", 1.0)), ("variable", var("x"))] {
            let props =
                || Props { fills: Some(vec![Fill::solid(color.clone())]), ..Props::default() };
            let shaded =
                || TextProps { shading: Some(Some(color.clone())), ..TextProps::default() };
            for cmd in [
                Command::Set { id: t.clone(), props: props() },
                Command::Format { id: t.clone(), range: None, props: shaded() },
                Command::AddTextStyle { name: "New".into(), props: shaded() },
                Command::SetTextStyle { id: s.clone(), name: None, grep: None, props: shaded() },
            ] {
                assert_eq!(d.apply(cmd).err(), Some(Error::NotFound { what, id: "x".into() }));
            }
        }
        let gone = || Value::Color(bound("x", 1.0));
        for made in [
            variable(&mut d, &c, "New", gone()).map(drop),
            set_value(&mut d, &v, &mode, gone()).map(drop),
        ] {
            assert_eq!(made.err(), Some(Error::NotFound { what: "swatch", id: "x".into() }));
        }
    }

    #[test]
    fn a_shaded_text_keeps_the_color_of_a_deleted_swatch_or_variable() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0; 4]);
        let red = process(0.0, 1.0, 1.0, 0.0);
        let spot = swatch(&mut d, "Red", red.clone(), true).unwrap();
        let (c, _) = collection(&mut d, "Theme");
        let ink = variable(&mut d, &c, "Ink", Value::Color(red.clone())).unwrap();
        for (color, delete) in [
            (bound(&spot, 1.0), Command::DeleteSwatch { id: spot.clone() }),
            (var(&ink), Command::DeleteVariable { id: ink.clone() }),
        ] {
            let props = TextProps { shading: Some(Some(color)), ..TextProps::default() };
            d.apply(Command::Format { id: t.clone(), range: None, props }).unwrap();
            d.apply(delete).unwrap();
            let shading = value(&d.meta(d.node(&t).unwrap()), "shading").unwrap();
            assert_eq!(shading, loro(&red).unwrap());
        }
    }

    #[test]
    fn a_fill_bound_to_a_color_variable_takes_the_mode_of_its_frame_or_page() {
        let (mut d, p) = empty();
        let (c, light) = collection(&mut d, "Theme");
        let dark = d
            .apply(Command::AddMode { collection: c.clone(), name: "Dark".into() })
            .unwrap()
            .remove(0);
        let bg = variable(&mut d, &c, "Bg", Value::Color(Color::Rgb(0xff0000ff))).unwrap();
        set_value(&mut d, &bg, &dark, Value::Color(Color::Rgb(0x0000ffff))).unwrap();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 10.0, 10.0]);
        let r = create(&mut d, &f, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        set(&mut d, &r, Props { fills: Some(vec![Fill::solid(var(&bg))]), ..Props::default() });
        let red = [1.0, 0.0, 0.0, 1.0];
        let blue = [0.0, 0.0, 1.0, 1.0];
        assert_eq!(solid_colors(&d)[1], red);
        use_mode(&mut d, &p, &c, Some(&dark));
        assert_eq!(solid_colors(&d)[1], blue);
        use_mode(&mut d, &f, &c, Some(&light));
        assert_eq!(solid_colors(&d)[1], red);
        let s = d.snapshot();
        assert_eq!(s.pages[0].modes[&c], dark);
        let fr = &s.pages[0].children[0];
        assert_eq!(fr.modes[&c], light);
        assert_eq!(children(fr)[0].style.fills, [Fill::solid(var(&bg))]);
        use_mode(&mut d, &f, &c, None);
        assert_eq!(solid_colors(&d)[1], blue);
    }

    #[test]
    fn a_range_bound_to_a_color_variable_takes_the_mode_of_the_page_it_shows_on() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let (c, _) = collection(&mut d, "Theme");
        let dark = d
            .apply(Command::AddMode { collection: c.clone(), name: "Dark".into() })
            .unwrap()
            .remove(0);
        let ink = variable(&mut d, &c, "Ink", Value::Color(Color::Rgb(0xff0000ff))).unwrap();
        set_value(&mut d, &ink, &dark, Value::Color(Color::Rgb(0x0000ffff))).unwrap();
        let a = fixed_text(&mut d, &p1, [0.0, 0.0, 100.0, LEADING + 1.0]);
        let b = fixed_text(&mut d, &p2, [0.0, 0.0, 100.0, 100.0]);
        set_text(&mut d, &a, "Hi\nHo");
        thread(&mut d, &a, &b).unwrap();
        let red = TextProps { fill: Some(var(&ink)), ..TextProps::default() };
        format(&mut d, &a, Some([0, 5]), red).unwrap();
        let m = add_master(&mut d);
        let t = create(&mut d, &m, NewKind::Text, [0.0, 200.0, 0.0, 0.0]);
        set_text(&mut d, &t, "Yo");
        let red = TextProps { fill: Some(var(&ink)), ..TextProps::default() };
        format(&mut d, &t, Some([0, 2]), red).unwrap();
        use_master(&mut d, &p2, Some(&m)).unwrap();
        use_mode(&mut d, &p2, &c, Some(&dark));
        let glyphs = |d: &Doc, p: &str| {
            d.render(p)
                .into_iter()
                .filter_map(|o| match o {
                    Op::GlyphRun { paint: Paint::Solid { color, .. }, .. } => Some(color),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(glyphs(&d, &p1), [[1.0, 0.0, 0.0, 1.0]]);
        assert_eq!(glyphs(&d, &p2), [[0.0, 0.0, 1.0, 1.0]; 2]);
    }

    #[test]
    fn bound_numbers_follow_their_variable_in_their_unit_until_set_directly() {
        let (mut d, p) = empty();
        let (c, _) = collection(&mut d, "Sizes");
        let big = d
            .apply(Command::AddMode { collection: c.clone(), name: "Big".into() })
            .unwrap()
            .remove(0);
        let size = variable(&mut d, &c, "Size", Value::Number(10.0)).unwrap();
        let half = variable(&mut d, &c, "Half", Value::Number(50.0)).unwrap();
        set_value(&mut d, &size, &big, Value::Number(20.0)).unwrap();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 100.0, 100.0]);
        let r = create(&mut d, &f, NewKind::Rect, [5.0, 5.0, 1.0, 1.0]);
        for prop in ["w", "radius", "strokeWeight"] {
            bind(&mut d, &r, prop, Some(&size)).unwrap();
        }
        bind(&mut d, &r, "opacity", Some(&half)).unwrap();
        let rect = |d: &Doc| {
            let pg = page(d);
            let n = &children(&pg.children[0])[0];
            let radius = match n.kind {
                Kind::Shape(Shape::Rect { radius, .. }) => radius,
                _ => -1.0,
            };
            (n.w, radius, n.style.stroke_weight, n.style.opacity)
        };
        let mm = |v: f64| v * MM;
        assert_eq!(rect(&d), (mm(10.0), mm(10.0) as f32, 10.0, 0.5));
        assert!(page(&d).children[0].bindings.is_empty());
        assert_eq!(children(&page(&d).children[0])[0].bindings["w"], size);
        use_mode(&mut d, &f, &c, Some(&big));
        assert_eq!(rect(&d).0, mm(20.0));
        d.apply(Command::Undo).unwrap();
        assert_eq!(rect(&d).0, mm(10.0));
        set(&mut d, &r, Props { radius: Some(1.0), ..Props::default() });
        d.apply(Command::SetFrame { id: r.clone(), x: 5.0, y: 5.0, w: 3.0, h: 1.0, crop: false })
            .unwrap();
        set_value(&mut d, &size, &big, Value::Number(30.0)).unwrap();
        use_mode(&mut d, &f, &c, Some(&big));
        assert_eq!(rect(&d), (3.0, 1.0, 30.0, 0.5));
        let pg = page(&d);
        let bindings = &children(&pg.children[0])[0].bindings;
        assert_eq!(bindings.keys().collect::<Vec<_>>(), ["opacity", "strokeWeight"]);
        bind(&mut d, &r, "strokeWeight", None).unwrap();
        assert_eq!(
            bind(&mut d, &r, "name", Some(&size)).err(),
            Some(Error::NotBindable { prop: "name".into() })
        );
        let color = variable(&mut d, &c, "Ink", Value::Color(Color::Rgb(0))).unwrap();
        assert_eq!(bind(&mut d, &r, "w", Some(&color)).err(), Some(Error::BindType));
    }

    #[test]
    fn the_first_variable_makes_its_collection_and_a_copy_keeps_every_mode() {
        let (mut d, _) = empty();
        let add = |d: &mut Doc| {
            d.apply(Command::AddVariable {
                collection: None,
                name: Name::Next { next: "Number".into() },
                value: Value::Number(1.0),
            })
            .unwrap()
            .remove(0)
        };
        let v = add(&mut d);
        let cs = d.list::<Collection>("collections");
        let c = cs[0].id.clone();
        assert_eq!(cs[0].name, "Variables");
        let mode = d
            .apply(Command::AddMode { collection: c.clone(), name: "Dark".into() })
            .unwrap()
            .remove(0);
        set_value(&mut d, &v, &mode, Value::Number(2.0)).unwrap();
        add(&mut d);
        assert_eq!(d.list::<Collection>("collections").len(), 1);
        let copy = d.apply(Command::DuplicateVariable { id: v.clone() }).unwrap().remove(0);
        let all = d.list::<Variable>("variables");
        let names: Vec<&str> = all.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["Number 1", "Number 2", "Number 3"]);
        let copy = all.iter().find(|x| x.id == copy).unwrap();
        assert_eq!(copy.values.get(&mode), Some(&Value::Number(2.0)));
        assert!(d.apply(Command::DuplicateVariable { id: "x".into() }).is_err());
    }

    #[test]
    fn a_bound_side_is_fixed_and_a_table_scales_its_columns_to_it() {
        let (mut d, p) = empty();
        let (c, light) = collection(&mut d, "Sizes");
        let v = variable(&mut d, &c, "Width", Value::Number(60.0)).unwrap();
        let table = create(&mut d, &p, NewKind::Table, [0.0, 0.0, 90.0, 60.0]);
        let sizes = Table { columns: vec![15.0, 30.0, 45.0], rows: vec![20.0; 3] };
        let Table { columns, rows } = sizes;
        d.apply(Command::SizeTable { id: table.clone(), columns, rows }).unwrap();
        let t = create(&mut d, &p, NewKind::Text, [0.0, 200.0, 0.0, 0.0]);
        set_text(&mut d, &t, "Hi");
        for id in [&table, &t] {
            bind(&mut d, id, "w", Some(&v)).unwrap();
        }
        let table_of = |d: &Doc| d.table(d.node(&table).unwrap()).unwrap().columns;
        let width = |d: &Doc, id: &str| d.bounds(d.node(id).unwrap())[2];
        for (mm, columns) in [(60.0, [10.0, 20.0, 30.0]), (120.0, [20.0, 40.0, 60.0])] {
            set_value(&mut d, &v, &light, Value::Number(mm)).unwrap();
            assert!([&table, &t].iter().all(|id| (width(&d, id) - mm * MM).abs() < 1e-6));
            let apart = |(a, b): (f64, f64)| (a - b * MM).abs();
            assert!(table_of(&d).into_iter().zip(columns).map(apart).all(|v| v < 0.01));
        }
        set_value(&mut d, &v, &light, Value::Number(0.0)).unwrap();
        set_value(&mut d, &v, &light, Value::Number(60.0)).unwrap();
        assert!((width(&d, &table) - 60.0 * MM).abs() < 1e-6);
        let hug = Sizing { horizontal: Size::Hug, vertical: Size::Hug };
        set(&mut d, &t, Props { sizing: Some(hug), ..Props::default() });
        assert!(d.bindings(d.node(&t).unwrap()).is_empty() && width(&d, &t) < 60.0);
    }

    #[test]
    fn a_variable_made_from_a_bindable_value_resolves_to_that_value() {
        let (mut d, p) = empty();
        let (c, _) = collection(&mut d, "Values");
        for (i, &(prop, scale)) in BINDABLE.iter().enumerate().skip(1) {
            let kind = if prop == "size" { NewKind::Text } else { NewKind::Frame };
            let n = create(&mut d, &p, kind, [0.0, 0.0, 50.0, 50.0]);
            let value = 0.1 + i as f64 * 0.05;
            let v = variable(&mut d, &c, prop, Value::Number(value / scale)).unwrap();
            bind(&mut d, &n, prop, Some(&v)).unwrap();
            let id = d.node(&n).unwrap();
            let got = match prop {
                "w" => d.bounds(id)[2],
                "h" => d.bounds(id)[3],
                _ => num(&d.meta(d.story(id)), prop),
            };
            assert!((got - value).abs() < 1e-9, "{prop}: {got} != {value}");
        }
    }

    #[test]
    fn collections_modes_and_variables_are_renamed_and_deleted_and_users_keep_their_values() {
        let (mut d, p) = empty();
        let (c, first) = collection(&mut d, "Theme");
        let dark = d
            .apply(Command::AddMode { collection: c.clone(), name: "Dark".into() })
            .unwrap()
            .remove(0);
        let spot = swatch(&mut d, "HKS 57", process(0.0, 1.0, 0.0, 0.0), true).unwrap();
        let ink = variable(&mut d, &c, "Ink", Value::Color(Color::Rgb(0xff0000ff))).unwrap();
        let size = variable(&mut d, &c, "Size", Value::Number(2.0)).unwrap();
        assert_eq!(
            variable(&mut d, &c, "Ink", Value::Number(1.0)).err(),
            Some(Error::VariableExists { name: "Ink".into() })
        );
        assert_eq!(
            set_value(&mut d, &ink, &dark, Value::Number(1.0)).err(),
            Some(Error::VariableType)
        );
        assert_eq!(
            set_value(&mut d, &ink, &dark, Value::Color(var(&ink))).err(),
            Some(Error::VariableInVariable)
        );
        set_value(&mut d, &ink, &dark, Value::Color(bound(&spot, 0.5))).unwrap();
        d.apply(Command::SetCollection { id: c.clone(), name: "Brand".into() }).unwrap();
        d.apply(Command::SetMode { collection: c.clone(), id: dark.clone(), name: "Night".into() })
            .unwrap();
        let s = d.snapshot();
        assert_eq!(s.palette.collections[0].name, "Brand");
        assert_eq!(s.palette.collections[0].modes[1].name, "Night");

        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        set(
            &mut d,
            &r,
            Props {
                fills: Some(vec![Fill::solid(Color::Variable {
                    variable: ink.clone(),
                    alpha: 0.5,
                })]),
                ..Props::default()
            },
        );
        bind(&mut d, &r, "radius", Some(&size)).unwrap();
        use_mode(&mut d, &r, &c, Some(&dark));
        d.apply(Command::DeleteVariable { id: ink.clone() }).unwrap();
        d.apply(Command::DeleteVariable { id: size.clone() }).unwrap();
        let n = &page(&d).children[0];
        assert_eq!(
            n.style.fills,
            [Fill::solid(Color::Swatch { swatch: spot.clone(), tint: 0.5, alpha: 0.5 })]
        );
        assert!(n.bindings.is_empty());
        assert_eq!(n.kind, Kind::Shape(Shape::Rect { radius: 2.0 * MM as f32, corners: vec![] }));

        let ink = variable(&mut d, &c, "Ink", Value::Color(bound(&spot, 1.0))).unwrap();
        d.apply(Command::DeleteSwatch { id: spot }).unwrap();
        assert_eq!(
            d.snapshot().palette.variables[0].values[&first],
            Value::Color(process(0.0, 1.0, 0.0, 0.0))
        );
        use_mode(&mut d, &p, &c, Some(&first));
        assert!(d.apply(Command::DeleteMode { collection: c.clone(), id: first.clone() }).is_ok());
        assert_eq!(page(&d).modes, Modes::new());
        assert_eq!(d.snapshot().palette.variables[0].values.keys().collect::<Vec<_>>(), [&dark]);
        assert_eq!(
            d.apply(Command::DeleteMode { collection: c.clone(), id: dark }).err(),
            Some(Error::LastMode)
        );
        set(&mut d, &r, Props { fills: Some(vec![Fill::solid(var(&ink))]), ..Props::default() });
        d.apply(Command::DeleteCollection { id: c }).unwrap();
        let s = d.snapshot();
        assert_eq!(s.pages[0].children[0].modes, Modes::new());
        assert!(s.palette.collections.is_empty() && s.palette.variables.is_empty());
        assert_eq!(s.pages[0].children[0].style.fills, [Fill::solid(process(0.0, 1.0, 0.0, 0.0))]);
    }
}
