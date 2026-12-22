/** Small made-up files for the browser tests. */
export const people = (rows: number, first = 'Zyxomma Unique') => ({
  name: 'people.csv',
  mimeType: 'text/csv',
  buffer: Buffer.from(
    ['job,town,age', `${first},Leeds,41`, ...Array.from({ length: rows - 1 }, (_, i) => `${['nurse', 'judge', 'baker'][i % 3]},${['Leeds', 'York'][i % 2]},${20 + (i % 50)}`)].join('\n'),
  ),
});

export const file = (name: string, content: string | Buffer) => ({ name, mimeType: 'text/csv', buffer: Buffer.from(content as string) });
