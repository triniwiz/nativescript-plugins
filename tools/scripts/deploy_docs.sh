#!/usr/bin/env sh

set -e

npm run docs:build

cd docs/src/.vitepress/dist

touch .nojekyll

git init
git checkout -b gh-pages
git add -A
git commit -m 'deploy'

git push -f git@github.com:triniwiz/nativescript-plugins.git gh-pages:gh-pages

cd -
