/**
 * Shift-click range selection for the tick-box lists.
 *
 * Returns the keys from the anchor (the last row clicked) to the clicked row, inclusive, in list order. Returns just the
 * clicked key when there is no anchor or the anchor is no longer in the list (filtered out, removed).
 */
export function rangeKeys<K>(keys: readonly K[], anchor: K | null | undefined, target: K): K[] {
	const to = keys.indexOf(target)
	const from = anchor === null || anchor === undefined ? -1 : keys.indexOf(anchor)
	if (to < 0) return [target]
	if (from < 0) return [target]
	return keys.slice(Math.min(from, to), Math.max(from, to) + 1)
}

/** Adds or removes each key, returning a new set. */
export function withKeys<K>(set: ReadonlySet<K>, keys: readonly K[], on: boolean): Set<K> {
	const next = new Set(set)
	for (const key of keys) {
		if (on) next.add(key)
		else next.delete(key)
	}
	return next
}
