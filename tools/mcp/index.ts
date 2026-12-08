import { main } from '../../mcp/src/cli.ts';
import { preview } from './preview.ts';

const [command, ...args] = process.argv.slice(2);
if (command === 'preview') console.log(JSON.stringify(await preview(args), null, 2));
else await main(process.argv.slice(2));
