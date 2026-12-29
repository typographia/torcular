use crate::model::LABELS;
use crate::quant::sigmoid;

#[derive(Clone, Debug)]
pub struct Detection {
    pub class_id: usize,
    pub label: &'static str,
    pub score: f32,
    pub corners: [[f64; 2]; 4],
    pub rank: usize,
}

impl Detection {
    pub fn bbox(&self) -> [f64; 4] {
        let mut x0 = f64::INFINITY;
        let mut y0 = f64::INFINITY;
        let mut x1 = f64::NEG_INFINITY;
        let mut y1 = f64::NEG_INFINITY;
        for c in self.corners {
            x0 = x0.min(c[0]);
            y0 = y0.min(c[1]);
            x1 = x1.max(c[0]);
            y1 = y1.max(c[1]);
        }
        [x0, y0, x1, y1]
    }
}

pub fn postprocess(
    logits: &[f32],
    pred_boxes: &[f32],
    relative: &[f32],
    successor: &[f32],
    width: usize,
    height: usize,
    threshold: f32,
) -> Vec<Detection> {
    let num_queries = 300usize;
    let num_classes = 25usize;
    let mut flat_scores = Vec::with_capacity(num_queries * num_classes);
    for value in logits.iter().take(num_queries * num_classes) {
        flat_scores.push(sigmoid(*value));
    }
    let mut order: Vec<usize> = (0..flat_scores.len()).collect();
    order.sort_by(|&a, &b| {
        flat_scores[b]
            .partial_cmp(&flat_scores[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.cmp(&b))
    });
    order.truncate(num_queries);
    struct Pending {
        query: usize,
        class: usize,
        score: f32,
        corners: [[f64; 2]; 4],
    }
    let mut kept = Vec::new();
    for flat in order {
        let score = flat_scores[flat];
        if score < threshold {
            continue;
        }
        let query = flat / num_classes;
        let class = flat % num_classes;
        let base = query * 10;
        let cx = pred_boxes[base] as f64;
        let cy = pred_boxes[base + 1] as f64;
        let mut corners = [[0.0f64; 2]; 4];
        for k in 0..4 {
            corners[k][0] = (cx + pred_boxes[base + 2 + k * 2] as f64 - 0.5) * width as f64;
            corners[k][1] = (cy + pred_boxes[base + 3 + k * 2] as f64 - 0.5) * height as f64;
        }
        kept.push(Pending {
            query,
            class,
            score,
            corners,
        });
    }
    if kept.is_empty() {
        return Vec::new();
    }
    let mut unique: Vec<usize> = kept.iter().map(|item| item.query).collect();
    unique.sort_unstable();
    unique.dedup();
    let n = unique.len();
    let mut sub_rel = vec![0.0f32; n * n];
    let mut sub_succ = vec![0.0f32; n * n];
    for r in 0..n {
        for c in 0..n {
            let src = unique[r] * num_queries + unique[c];
            sub_rel[r * n + c] = relative.get(src).copied().unwrap_or(0.0);
            sub_succ[r * n + c] = successor.get(src).copied().unwrap_or(0.0);
        }
    }
    let ranks = decode_reading_order(&sub_rel, &sub_succ, n);
    let mut ordered: Vec<(usize, Pending)> = kept
        .into_iter()
        .map(|item| {
            let local = unique.binary_search(&item.query).unwrap_or(0);
            (ranks[local], item)
        })
        .collect();
    ordered.sort_by_key(|(rank, _)| *rank);
    ordered
        .into_iter()
        .map(|(rank, item)| Detection {
            class_id: item.class,
            label: LABELS.get(item.class).copied().unwrap_or("text"),
            score: item.score,
            corners: item.corners,
            rank,
        })
        .collect()
}

fn sigmoid_f64(value: f64) -> f64 {
    if value >= 0.0 {
        1.0 / (1.0 + libm::exp(-value))
    } else {
        let e = libm::exp(value);
        e / (1.0 + e)
    }
}

fn decode_reading_order(relative: &[f32], successor: &[f32], n: usize) -> Vec<usize> {
    if n <= 1 {
        return vec![0; n];
    }
    let mut edges: Vec<((usize, usize), f32)> = Vec::new();
    for row in 0..n {
        for col in 0..n {
            let value = successor[row * n + col];
            if row != col && value > 0.0 {
                edges.push(((row, col), value));
            }
        }
    }
    let dag = remove_cycles(n, edges);
    let components = connected_components(n, &dag);
    let mut relative_scores = vec![0.0f64; n * n];
    for row in 0..n {
        for col in 0..n {
            relative_scores[row * n + col] = if row == col {
                0.0
            } else {
                sigmoid_f64(f64::from(relative[row * n + col]))
            };
        }
    }
    let mut node_votes = vec![0.0f64; n];
    for col in 0..n {
        for row in 0..n {
            node_votes[col] += relative_scores[row * n + col];
        }
    }
    let mut component_orders: Vec<(f64, Vec<usize>)> = Vec::new();
    for mut component in components {
        if component.len() == 1 {
            component_orders.push((node_votes[component[0]], component));
            continue;
        }
        component.sort_unstable();
        let mut local_index = vec![usize::MAX; n];
        for (local, node) in component.iter().enumerate() {
            local_index[*node] = local;
        }
        let local_edges: Vec<(usize, usize)> = dag
            .iter()
            .filter(|(a, b)| local_index[*a] != usize::MAX && local_index[*b] != usize::MAX)
            .map(|(a, b)| (local_index[*a], local_index[*b]))
            .collect();
        let mut local_scores = vec![0.0f64; component.len() * component.len()];
        for (row, node) in component.iter().enumerate() {
            for (column, other) in component.iter().enumerate() {
                local_scores[row * component.len() + column] = relative_scores[node * n + other];
            }
        }
        let local_order = topological_sort(component.len(), &local_edges, &local_scores);
        let order: Vec<usize> = local_order.iter().map(|local| component[*local]).collect();
        let mean = order.iter().map(|node| node_votes[*node]).sum::<f64>() / order.len() as f64;
        component_orders.push((mean, order));
    }
    component_orders.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut ranks = vec![0usize; n];
    let mut rank = 0;
    for (_, order) in component_orders {
        for node in order {
            ranks[node] = rank;
            rank += 1;
        }
    }
    ranks
}

fn remove_cycles(n: usize, mut edges: Vec<((usize, usize), f32)>) -> Vec<(usize, usize)> {
    while let Some(cycle) = find_cycle(n, &edges) {
        let mut weakest_index = 0;
        let mut weakest = f32::INFINITY;
        for step in 0..cycle.len() {
            let edge = (cycle[step], cycle[(step + 1) % cycle.len()]);
            let value = edges
                .iter()
                .find(|(key, _)| *key == edge)
                .map(|(_, value)| *value)
                .unwrap_or(f32::INFINITY);
            if value < weakest {
                weakest = value;
                weakest_index = step;
            }
        }
        let drop = (
            cycle[weakest_index],
            cycle[(weakest_index + 1) % cycle.len()],
        );
        edges.retain(|(key, _)| *key != drop);
    }
    edges.into_iter().map(|(key, _)| key).collect()
}

fn find_cycle(n: usize, edges: &[((usize, usize), f32)]) -> Option<Vec<usize>> {
    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); n];
    for ((from, to), _) in edges {
        adjacency[*from].push(*to);
    }
    let mut visited = vec![false; n];
    let mut on_path = vec![false; n];
    for node in 0..n {
        if visited[node] {
            continue;
        }
        let mut path = Vec::new();
        if let Some(cycle) = visit(node, &adjacency, &mut visited, &mut on_path, &mut path) {
            return Some(cycle);
        }
    }
    None
}

fn visit(
    node: usize,
    adjacency: &[Vec<usize>],
    visited: &mut [bool],
    on_path: &mut [bool],
    path: &mut Vec<usize>,
) -> Option<Vec<usize>> {
    visited[node] = true;
    on_path[node] = true;
    path.push(node);
    for &neighbor in &adjacency[node] {
        if !visited[neighbor] {
            if let Some(cycle) = visit(neighbor, adjacency, visited, on_path, path) {
                return Some(cycle);
            }
        } else if on_path[neighbor] {
            let start = path.iter().position(|&item| item == neighbor)?;
            return Some(path[start..].to_vec());
        }
    }
    path.pop();
    on_path[node] = false;
    None
}

fn connected_components(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..n).collect();
    for (from, to) in edges {
        union(&mut parent, *from, *to);
    }
    let mut root_component = vec![usize::MAX; n];
    let mut components: Vec<Vec<usize>> = Vec::new();
    for node in 0..n {
        let root = find_root(&mut parent, node);
        if root_component[root] == usize::MAX {
            root_component[root] = components.len();
            components.push(Vec::new());
        }
        components[root_component[root]].push(node);
    }
    components
}

fn find_root(parent: &mut [usize], node: usize) -> usize {
    if parent[node] != node {
        let root = find_root(parent, parent[node]);
        parent[node] = root;
    }
    parent[node]
}

fn union(parent: &mut [usize], left: usize, right: usize) {
    let left_root = find_root(parent, left);
    let right_root = find_root(parent, right);
    if left_root != right_root {
        parent[right_root] = left_root;
    }
}

fn topological_sort(n: usize, edges: &[(usize, usize)], scores: &[f64]) -> Vec<usize> {
    let mut in_degree = vec![0usize; n];
    let mut graph: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (from, to) in edges {
        graph[*from].push(*to);
        in_degree[*to] += 1;
    }
    let mut candidates: Vec<usize> = (0..n).filter(|&node| in_degree[node] == 0).collect();
    let mut order = Vec::with_capacity(n);
    while !candidates.is_empty() {
        let best = if candidates.len() == 1 {
            candidates[0]
        } else {
            let mut best = candidates[0];
            let mut best_score = -1.0f64;
            for &candidate in &candidates {
                let score: f64 = candidates
                    .iter()
                    .filter(|&&other| other != candidate)
                    .map(|&other| scores[candidate * n + other])
                    .sum();
                if score > best_score || (score == best_score && candidate < best) {
                    best_score = score;
                    best = candidate;
                }
            }
            best
        };
        candidates.retain(|&candidate| candidate != best);
        order.push(best);
        for &neighbor in &graph[best] {
            in_degree[neighbor] = in_degree[neighbor].saturating_sub(1);
            if in_degree[neighbor] == 0 {
                candidates.push(neighbor);
            }
        }
    }
    if order.len() < n {
        for node in 0..n {
            if !order.contains(&node) {
                order.push(node);
            }
        }
    }
    order
}
