const React = require('react');
const { createRoot } = require('react-dom/client');
window.React = React;

function CounterFixture() {
  const [count, setCount] = React.useState(3);
  return React.createElement(
    'section',
    { 'data-testid': 'counter-fixture' },
    React.createElement('h1', null, 'Vyom React inspection fixture'),
    React.createElement('p', { id: 'counter-value' }, `Count: ${count}`),
    React.createElement(
      'button',
      { id: 'increment', onClick: () => setCount(value => value + 1) },
      'Increment',
    ),
  );
}

createRoot(document.getElementById('root')).render(
  React.createElement(CounterFixture),
);
