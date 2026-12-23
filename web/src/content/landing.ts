// The words on the landing page. Every number comes from hero-data.json, which the engine makes.
export const hero = {
  title: ['Share the data.', 'Not the people in it.'],
  lead: 'Turn a CSV of real people into invented ones, in your browser. Nothing is uploaded.',
  start: 'Try it with your CSV',
  sample: 'or use sample data',
  known: 'You know three things about Nadia',
  everyone: 'Every row in the file',
  // In the same order as `facts` in hero-data.json.
  facts: ['She lives in M4C', 'She was born in 1987', 'She’s a woman'],
  made: 'Nadia and her clinic are fictional.',
  switch: 'Which file to look in',
  real: { label: 'Real file', file: 'clinic_visits.csv', note: 'names removed' },
  synthetic: { label: 'Synthetic copy', file: 'clinic_visits-synthetic.csv', note: 'made by PengSynth' },
};

export const count = (n: number) => n.toLocaleString('en-US');

const SMALL = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine', 'Ten'];
export const inWords = (n: number) => SMALL[n] ?? count(n);
