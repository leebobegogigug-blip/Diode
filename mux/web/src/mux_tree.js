let splitSeq = 1;

export function makeLeaf(id, payload) {
  return {
    type: "leaf",
    id,
    ...payload,
  };
}

export function clampRatio(r) {
  const num = Number.isFinite(r) ? r : 0.5;
  return Math.max(0.15, Math.min(0.85, Math.round(num * 1000) / 1000));
}

export function splitNode(node, targetId, dir, newLeaf, ratio = 0.5) {
  if (!node) return newLeaf;
  if (node.type === "leaf") {
    if (node.id === targetId) {
      return {
        type: "split",
        splitId: "sp" + splitSeq++,
        dir: dir === "v" ? "v" : "h",
        ratio: clampRatio(ratio),
        a: node,
        b: newLeaf,
      };
    }
    return node;
  }
  return {
    ...node,
    a: splitNode(node.a, targetId, dir, newLeaf, ratio),
    b: splitNode(node.b, targetId, dir, newLeaf, ratio),
  };
}

export function setSplitRatio(node, splitId, nextRatio) {
  if (!node || node.type === "leaf") return node;
  if (node.splitId === splitId) {
    return { ...node, ratio: clampRatio(nextRatio) };
  }
  return {
    ...node,
    a: setSplitRatio(node.a, splitId, nextRatio),
    b: setSplitRatio(node.b, splitId, nextRatio),
  };
}

export function listLeaves(node, out = []) {
  if (!node) return out;
  if (node.type === "leaf") {
    out.push(node);
  } else {
    listLeaves(node.a, out);
    listLeaves(node.b, out);
  }
  return out;
}

export function listLeafIds(node) {
  return listLeaves(node).map((l) => l.id);
}

export function findLeaf(node, id) {
  if (!node) return null;
  if (node.type === "leaf") return node.id === id ? node : null;
  return findLeaf(node.a, id) || findLeaf(node.b, id);
}

export function nextLeafId(node, currentId, delta = 1) {
  const ids = listLeafIds(node);
  if (ids.length === 0) return null;
  const idx = ids.indexOf(currentId);
  if (idx === -1) return ids[0];
  const next = (idx + delta + ids.length) % ids.length;
  return ids[next];
}

export function removeNode(node, targetId) {
  if (!node) return null;
  if (node.type === "leaf") {
    return node.id === targetId ? null : node;
  }
  const nextA = removeNode(node.a, targetId);
  const nextB = removeNode(node.b, targetId);
  if (!nextA && !nextB) return null;
  if (!nextA) return nextB;
  if (!nextB) return nextA;
  return { ...node, a: nextA, b: nextB };
}
