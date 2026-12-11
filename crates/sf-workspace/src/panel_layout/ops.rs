use super::*;

impl PanelLayout {
    /// 指定Panelの端へ追加する。同方向の並びは一つの配列で保持する。
    pub(crate) fn insert_at_edge(
        &mut self,
        panel: &PanelId,
        new_panel: PanelId,
        axis: Axis,
        before: bool,
    ) -> bool {
        match self {
            Self::Panel(id) if id == panel => {
                let old = Self::Panel(id.clone());
                let new = Self::Panel(new_panel);
                *self = Self::Arrangement {
                    axis,
                    children: if before {
                        vec![new, old]
                    } else {
                        vec![old, new]
                    },
                    weights: vec![0.5, 0.5],
                };
                true
            }
            Self::Panel(_) => false,
            Self::Arrangement {
                axis: current,
                children,
                weights,
            } => {
                if *current == axis
                    && let Some(index) = children
                        .iter()
                        .position(|child| matches!(child, Self::Panel(id) if id == panel))
                {
                    children.insert(index + usize::from(!before), Self::Panel(new_panel));
                    *weights = vec![1.0 / children.len() as f32; children.len()];
                    return true;
                }
                children
                    .iter_mut()
                    .any(|child| child.insert_at_edge(panel, new_panel.clone(), axis, before))
            }
        }
    }

    /// 空になったPanelを閉じ、残り一つなら内部の配置を畳む。
    pub(crate) fn remove(&mut self, panel: &PanelId) -> bool {
        let Self::Arrangement {
            children, weights, ..
        } = self
        else {
            return false;
        };
        if let Some(index) = children
            .iter()
            .position(|child| matches!(child, Self::Panel(id) if id == panel))
        {
            children.remove(index);
            weights.remove(index);
            if children.len() == 1 {
                *self = children.remove(0);
            } else {
                let sum: f32 = weights.iter().sum();
                if sum > 0.0 {
                    for weight in weights {
                        *weight /= sum;
                    }
                }
            }
            return true;
        }
        children.iter_mut().any(|child| child.remove(panel))
    }

    pub(crate) fn valid(&self) -> bool {
        fn check(node: &PanelLayout, seen: &mut std::collections::BTreeSet<PanelId>) -> bool {
            match node {
                PanelLayout::Panel(id) => seen.insert(id.clone()),
                PanelLayout::Arrangement {
                    children, weights, ..
                } => {
                    children.len() >= 2
                        && children.len() == weights.len()
                        && weights
                            .iter()
                            .all(|value| value.is_finite() && *value > 0.0)
                        && (weights.iter().sum::<f32>() - 1.0).abs() < 0.0001
                        && children.iter().all(|child| check(child, seen))
                }
            }
        }
        check(self, &mut std::collections::BTreeSet::new())
    }
}

impl PanelLayout {
    pub(crate) fn resize_boundary(
        &mut self,
        path: &[usize],
        pair: (usize, usize),
        delta: f32,
        available: f32,
        min_size: f32,
        close_threshold: f32,
    ) -> Result<Option<PanelId>, ()> {
        if !self.valid()
            || ![delta, available, min_size, close_threshold]
                .iter()
                .all(|v| v.is_finite())
            || available <= 0.0
            || min_size <= 0.0
            || close_threshold < 0.0
        {
            return Err(());
        }
        let (boundary, next) = pair;
        let mut node = self;
        for &index in path {
            let Self::Arrangement { children, .. } = node else {
                return Err(());
            };
            node = children.get_mut(index).ok_or(())?;
        }
        let Self::Arrangement {
            children, weights, ..
        } = node
        else {
            return Err(());
        };
        if next <= boundary || next >= children.len() || weights.len() != children.len() {
            return Err(());
        }
        let first = weights[boundary] * available + delta;
        let second = weights[next] * available - delta;
        if !first.is_finite() || !second.is_finite() {
            return Err(());
        }
        if delta < 0.0
            && first < close_threshold
            && let Self::Panel(id) = &children[boundary]
        {
            return Ok(Some(id.clone()));
        }
        if delta > 0.0
            && second < close_threshold
            && let Self::Panel(id) = &children[next]
        {
            return Ok(Some(id.clone()));
        }
        let combined = first + second;
        if !combined.is_finite() || combined < 2.0 * min_size {
            return Err(());
        }
        let first = first.clamp(min_size, combined - min_size);
        weights[boundary] = first / available;
        weights[next] = (combined - first) / available;
        Ok(None)
    }
}
