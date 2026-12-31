/** Draws an agreement the way it will be printed. */
import { Fragment, type ReactNode } from 'react';

/** Text between == and == is new, and gets a blue mark. */
const marked = (text: string): ReactNode => text.split('==').map((t, n) => (n % 2 ? <mark key={n}>{t}</mark> : <Fragment key={n}>{t}</Fragment>));

/** The first block lists the key terms, such as "Term: two years". */
const termsOf = (body: string) => (body.trim().split(/\n\s*\n/)[0] ?? '').split('\n').map((l) => /^([A-Z][a-z]+): (.+)$/.exec(l));
export const startsWithTerms = (body: string) => termsOf(body).every(Boolean);

export function Paper({ company, title, body }: { company: string; title: string; body: string }) {
  const blocks = body.trim().split(/\n\s*\n/);
  const terms = termsOf(body);
  const hasTerms = terms.every(Boolean);
  // One block of text with no parts is shown as it is, however cramped.
  if (blocks.length === 1 && !hasTerms) {
    return <article className="cramped" aria-label={title}><h3>Mutual non-disclosure agreement</h3>{body}</article>;
  }
  const parties = hasTerms ? (terms[0]?.[2] ?? '').split(' and ') : [];
  return (
    <article className="paper" aria-label={title}>
      <b>{company}</b>
      <h3>{hasTerms ? 'Mutual non-disclosure agreement' : title}</h3>
      {hasTerms && <dl>{terms.map((t) => <Fragment key={t?.[1]}><dt>{t?.[1]}</dt><dd>{marked(t?.[2] ?? '')}</dd></Fragment>)}</dl>}
      {blocks.slice(hasTerms ? 1 : 0).map((b, n) => {
        const [first = '', ...rest] = b.split('\n');
        return /^\d+\. /.test(first) && rest.length > 0 ? <Fragment key={n}><h4>{first}</h4><p>{marked(rest.join('\n'))}</p></Fragment> : <p key={n} style={{ marginTop: 12 }}>{marked(b)}</p>;
      })}
      {parties.length === 2 && <div className="signing">{parties.map((p) => <div key={p}>For {p}</div>)}</div>}
    </article>
  );
}
