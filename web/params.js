// A form for a project's parameters, from their JSON Schema. It holds only
// what differs from the defaults, so that a link to it stays short, and so
// that a default changed in the code changes here too.

const el = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const words = (name) => name.replaceAll('_', ' ');

function resolved(schema, root) {
  if (schema.$ref) {
    const target = schema.$ref.split('/').slice(1).reduce((at, key) => at[key], root);
    return { ...resolved(target, root), ...schema, $ref: undefined };
  }
  if (schema.allOf?.length === 1) return { ...resolved(schema.allOf[0], root), ...schema, allOf: undefined };
  return schema;
}

// A CSS color as #rrggbb, for a color picker: null if it isn't one.
function hex(color) {
  if (!color || !CSS.supports('color', color)) return null;
  const paint = document.createElement('canvas').getContext('2d');
  paint.fillStyle = color;
  return paint.fillStyle;
}

const get = (values, path) => path.reduce((at, key) => at?.[key], values);

function set(values, path, value) {
  const [key, ...rest] = path;
  if (rest.length) {
    values[key] ??= {};
    set(values[key], rest, value);
    if (!Object.keys(values[key]).length) delete values[key];
  } else if (value === undefined) delete values[key];
  else values[key] = value;
}

export class Form {
  constructor(home, changed) {
    this.home = home;
    this.changed = changed;
  }

  show(schema, values) {
    this.values = structuredClone(values);
    this.fields = new Map();
    this.home.replaceChildren(...this.group(schema, schema, [], undefined));
    if (!this.fields.size) this.home.append(el('p', { className: 'quiet', textContent: 'No parameters.' }));
  }

  group(schema, root, path, defaults) {
    return Object.entries(schema.properties ?? {}).map(([name, raw]) => {
      const property = resolved(raw, root);
      const fallback = raw.default ?? defaults?.[name] ?? property.default;
      const at = [...path, name];
      if (property.type === 'object' && property.properties) {
        return el(
          'fieldset',
          { title: property.description ?? '' },
          el('legend', { textContent: words(name) }),
          ...this.group(property, root, at, fallback),
        );
      }
      return this.field(name, property, at, fallback);
    });
  }

  field(name, schema, path, fallback) {
    const type = [schema.type].flat().find((type) => type !== 'null');
    const options = schema.enum ?? schema.oneOf?.map((option) => option.const).filter((option) => option !== undefined);
    const now = () => get(this.values, path) ?? fallback;
    const row = el('div', { className: 'field' });
    const problem = el('div', { className: 'problem' });
    const commit = (value) => {
      set(this.values, path, same(value, fallback) ? undefined : value);
      refresh();
      this.changed(this.values);
    };
    let input;
    let read;
    let write;
    const extra = [];
    if (options?.length) {
      input = el('select', {}, ...options.map((value) => el('option', { value: JSON.stringify(value), textContent: value })));
      read = () => JSON.parse(input.value);
      write = (value) => (input.value = JSON.stringify(value));
    } else if (type === 'boolean') {
      input = el('input', { type: 'checkbox' });
      read = () => input.checked;
      write = (value) => (input.checked = !!value);
    } else if (type === 'number' || type === 'integer') {
      const step = type === 'integer' ? 1 : 'any';
      input = el('input', { type: 'number', step, min: schema.minimum ?? '', max: schema.maximum ?? '' });
      read = () => {
        if (input.value === '' || !input.checkValidity()) throw new Error(input.validationMessage || 'a number is needed');
        return input.valueAsNumber;
      };
      write = (value) => (input.value = value ?? '');
    } else if (type === 'string') {
      input = el('input', { type: 'text', spellcheck: false });
      read = () => input.value;
      write = (value) => (input.value = value ?? '');
      if (/colou?r/.test(path.join()) || hex(fallback)) {
        const picker = el('input', { type: 'color', title: 'Pick a color' });
        picker.onchange = () => commit(picker.value);
        const text = write;
        write = (value) => {
          text(value);
          picker.value = hex(value) ?? '#cccccc';
        };
        extra.push(picker);
      }
    } else {
      // A list, or something no simple field holds, is edited as JSON.
      input = el('input', { type: 'text', spellcheck: false });
      read = () => JSON.parse(input.value);
      write = (value) => (input.value = JSON.stringify(value));
    }
    input.id = `param-${path.join('.')}`;
    const undo = el('button', { type: 'button', className: 'undo', textContent: '↺', title: `Back to ${JSON.stringify(fallback)}` });
    undo.onclick = () => commit(fallback);
    const refresh = () => {
      write(now());
      problem.textContent = '';
      row.classList.toggle('changed', !same(now(), fallback));
    };
    input.onchange = () => {
      let value;
      try {
        value = read();
      } catch (error) {
        problem.textContent = error.message;
        return;
      }
      commit(value);
    };
    const label = el('label', { htmlFor: input.id, textContent: words(name) });
    row.append(label, el('div', { className: 'inputs' }, ...extra, input, undo));
    if (schema.description) row.append(el('div', { className: 'about', textContent: schema.description.replaceAll('\n', ' ') }));
    row.append(problem);
    this.fields.set(path.join('.'), problem);
    refresh();
    return row;
  }

  // Shows what the project said is wrong, at the parameter it named. Returns
  // whether there was one to show it at.
  refuse(invalid) {
    this.fields.forEach((problem) => (problem.textContent = ''));
    const problem = invalid && this.fields.get(invalid.field);
    if (problem) problem.textContent = invalid.why;
    problem?.scrollIntoView({ block: 'nearest' });
    return !!problem;
  }
}
