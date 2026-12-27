import Component from '@glimmer/component';

export class Greeting extends Component {
  greet() {
    return format(this.args.name);
  }

  <template>
    <p>{{this.greet}}</p>
  </template>
}

const Badge = <template><span>new</span></template>;

function format(name) {
  return name.trim();
}

function* identifiers() {
  yield 1;
}

const shout = (text) => text.toUpperCase();

var legacy = function () {
  return shout('hello');
};

registry.lookup = (key) => registry.get(key);

const handlers = {
  onSelect: () => new Greeting(),
};

export default fallbackName = 'anonymous';
