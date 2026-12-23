// Changes of the boxes, stored one after the other for all pages. What is read
// from the project must wait for them: a page that shows a former state would
// then store it again.
let queue: Promise<void> = Promise.resolve();

/** Runs `action` after the previous ones. It must deal with its errors. */
export function enqueue(action: () => Promise<void>): Promise<void> {
  queue = queue.then(action, action);
  return queue;
}

/** Waits for the changes asked so far. */
export const settled = (): Promise<void> => queue;
