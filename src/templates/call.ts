try {
  const reply = await createClient(connection.call).echo.say({ text: "hello" });
  if (reply.text !== "hello") throw Error("Unexpected reply");
  console.log(reply.text);
} finally {
  connection.close();
}
