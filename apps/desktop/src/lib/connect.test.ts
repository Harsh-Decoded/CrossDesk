import { connectRequest } from "./connect";

describe("connectRequest", () => {
  it("asks the other person when no password is given", () => {
    expect(connectRequest(" K7QM-2XAD-4FTR ")).toEqual({
      address: "K7QM-2XAD-4FTR",
      method: "attended",
      remember: true,
    });
  });

  it("signs in with the password when one is given", () => {
    expect(connectRequest("192.168.1.31", "secret-pass")).toEqual({
      address: "192.168.1.31",
      method: "password",
      password: "secret-pass",
      remember: true,
    });
  });
});
