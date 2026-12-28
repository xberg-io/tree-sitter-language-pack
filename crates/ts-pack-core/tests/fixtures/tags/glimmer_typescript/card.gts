import Component from '@glimmer/component';

declare function loadCard(id: string): void;

interface Titled {
  title(): string;
}

abstract class BaseCard extends Component {
  abstract render(): void;
}

module Legacy {}

class Card extends BaseCard {
  <template>
    <h1>{{@title}}</h1>
  </template>
}

const card: Card = new Card();

const Badge = <template><span>new</span></template>;
