import type { APIRoute, GetStaticPaths } from 'astro';
import { getCollection } from 'astro:content';
import sharp from 'sharp';

export const getStaticPaths = (async () => {
  const guides = await getCollection('docs');
  return guides.flatMap(({ data: { demo } }) =>
    demo ? [{ params: { name: demo.name }, props: { frame: demo.frame } }] : [],
  );
}) satisfies GetStaticPaths;

// The first frame is a login prompt. Show the relevant step without loading a GIF.
export const GET: APIRoute = async ({ params, props }) => {
  const poster = await sharp(`public/demos/${params.name}.gif`, { page: props.frame })
    .webp({ lossless: true })
    .toBuffer();
  return new Response(new Uint8Array(poster), { headers: { 'Content-Type': 'image/webp' } });
};
