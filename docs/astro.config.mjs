import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://fedonman.github.io',
  base: '/sqwatch/',
  trailingSlash: 'always',
  integrations: [
    starlight({
      title: 'sqwatch',
      logo: { src: './public/favicon.svg', alt: '' },
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/fedonman/sqwatch' }],
      customCss: ['./src/site.css'],
      expressiveCode: {
        defaultProps: { wrap: true, frame: 'none' },
        styleOverrides: { borderRadius: '0.5rem' },
      },
      components: {
        Hero: './src/components/Overview.astro',
        MarkdownContent: './src/components/Guide.astro',
        Search: './src/components/Search.astro',
      },
      tableOfContents: false,
      sidebar: [
        { label: 'Introduction', items: ['', 'install'] },
        { label: 'Queue', items: ['queue', 'filters', 'sort', 'arrays', 'cancel'] },
        { label: 'Scheduling', items: ['priority', 'dependency', 'gpu', 'time'] },
        { label: 'Scripts and output', items: ['scripts', 'logs', 'panels', 'metrics', 'resize'] },
        { label: 'Reference', items: ['shortcuts', 'settings'] },
      ],
    }),
  ],
});
