import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';
import { defineCollection } from 'astro:content';
import { z } from 'astro/zod';

const demo = z.object({
  name: z.string().regex(/^[a-z-]+$/),
  frame: z.int().nonnegative(),
  alt: z.string().min(1),
});

export const collections = {
  docs: defineCollection({
    loader: docsLoader(),
    schema: docsSchema({ extend: z.object({ demo: demo.optional() }) }),
  }),
};
