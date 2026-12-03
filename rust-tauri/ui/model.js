export const basename = path => path.split(/[\\/]/).pop() || path;

export function mergePaths(entries, paths) {
  const known = new Set(entries.map(entry => entry.path));
  return [...entries, ...paths.filter(path => {
    if (known.has(path)) return false;
    known.add(path);
    return true;
  }).map(path => ({ path, state: 'pending', data: null, error: '' }))];
}

export function complete(entry, data, error = '') {
  return { path: entry.path, state: error ? 'error' : 'ready', data: error ? null : data, error };
}

export function visibleFields(fields, all) {
  return all ? fields : fields.filter(field => field.defaultVisible);
}

export function selectedEntry(entries, path) {
  return entries.find(entry => entry.path === path) || null;
}
