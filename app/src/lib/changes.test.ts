import { expect, test } from "vitest";
import { enqueue, settled } from "./changes";

test("stores the changes in order, before anything is read", async () => {
  const done: number[] = [];
  const slow = (value: number, delay: number) => async () => {
    await new Promise((resolve) => setTimeout(resolve, delay));
    done.push(value);
  };
  void enqueue(slow(1, 20));
  void enqueue(slow(2, 0));
  await settled();
  expect(done).toEqual([1, 2]);
});
