import 'dart:convert';
import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:yesql_studio/riverpods/server_provider.dart';

import '../app/data_interop.dart';
import '../data/data.dart';

class QueryStateNotifier extends StateNotifier<String> {
  QueryStateNotifier() : super("");

  void setQueryState(String message) => state = message;

  void addQueryState(String message) => state += "\n$message";
}

class SelectedDatabaseNotifier extends StateNotifier<String?> {
  SelectedDatabaseNotifier() : super(null);

  void setSelectedDatabase(String? db) => state = db;
}

final databaseStateMessage = StateNotifierProvider<QueryStateNotifier, String>(
  (ref) => QueryStateNotifier(),
);

final selectedDatabase = StateNotifierProvider<SelectedDatabaseNotifier, String?>((ref) => SelectedDatabaseNotifier());

final runQuery = AutoDisposeFutureProvider.family<Data, String>((
  ref,
  query,
) async {
  try {
    var serv = ref.watch(serverProvider).server;
    final process = await Process.start('yesql_client', [
      "${serv!.host}:${serv.port}",
      "-r",
    ]);

    process.stdin.write(query);
    await process.stdin.flush();
    await process.stdin.close();

    process.stderr
        .transform(utf8.decoder)
        .listen(
          (mesg) => ref.read(databaseStateMessage.notifier).addQueryState(mesg),
    );
    final output = await process.stdout.transform(utf8.decoder).join();
    if(output.startsWith("Error")) {
      ref.read(databaseStateMessage.notifier).addQueryState(output);
      throw Exception("Query failed");
    }
    Data data = DataInterop.decodeData(output);
    return data;
  } catch (err) {
    ref.read(databaseStateMessage.notifier).addQueryState(err.toString());
    rethrow;
  }
});

final getDatabases = FutureProvider<List<String>>((ref) async {
  Data rawData = await ref.read(runQuery("get_databases").future);
  if (rawData.datatype != DataType.list) {
    throw Exception("Could not query databases: ${rawData.toString()}");
  }
  List<Data> list = rawData.data as List<Data>;
  List<String> result = [];
  for (Data rawDatabase in list) {
    if(rawDatabase.datatype != DataType.string) {
      throw Exception("Invalid database name: ${rawDatabase.toString()}");
    }
    result.add(rawDatabase.data as String);
  }
  return result;
});

final getTables = FutureProvider<List<String>>((ref) async {
  String? database = ref.watch(selectedDatabase);
  if(database == null) {
    return [];
  }
  Data rawData = await ref.read(runQuery("use_database \"$database\" >>> get_tables").future);
  if (rawData.datatype != DataType.list) {
    throw Exception("Could not query tables: ${rawData.toString()}");
  }
  List<Data> list = rawData.data as List<Data>;
  List<String> result = [];
  for (Data rawTable in list) {
    if(rawTable.datatype != DataType.string) {
      throw Exception("Invalid table name: ${rawTable.toString()}");
    }
    result.add(rawTable.data as String);
  }
  return result;
});
