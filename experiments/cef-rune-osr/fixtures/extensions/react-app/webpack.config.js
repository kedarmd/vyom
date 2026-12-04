const path = require('node:path');
const webpack = require(path.join(process.env.VYOM_REACT_SOURCE_ROOT, 'node_modules/webpack'));

if (process.argv.includes('--build')) {
  const source = process.env.VYOM_REACT_SOURCE_ROOT;
  const built = path.join(source, 'build/oss-experimental');
  webpack(
    {
      mode: 'development',
      entry: process.env.VYOM_REACT_FIXTURE_ENTRY,
      output: {
        path: process.env.VYOM_REACT_FIXTURE_OUTPUT,
        filename: 'react-app.js',
      },
      resolve: {
        alias: {
          react: path.join(built, 'react'),
          'react-dom/client': path.join(built, 'react-dom/client'),
          'react-dom': path.join(built, 'react-dom'),
          'react-is': path.join(built, 'react-is'),
          scheduler: path.join(built, 'scheduler'),
        },
      },
    },
    (error, stats) => {
      if (error || stats.hasErrors()) {
        console.error(error || stats.toString({ all: false, errors: true }));
        process.exitCode = 1;
        return;
      }
      console.log(stats.toString({ all: false, assets: true, warnings: true }));
    },
  );
}
