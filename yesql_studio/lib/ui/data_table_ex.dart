import 'package:flutter/material.dart';
import 'package:flutter/src/widgets/framework.dart';
import 'package:flutter_resizable_container/flutter_resizable_container.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:trina_grid/trina_grid.dart';

import '../app/colors.dart';
import '../data/data.dart';

class DataTableEx extends ConsumerStatefulWidget {
  final List<Signature> header;
  final List<List<Data>> rows;

  const DataTableEx({required this.header, required this.rows});

  @override
  ConsumerState<ConsumerStatefulWidget> createState() =>
      _DataTableExState(header, rows);
}

class _DataTableExState extends ConsumerState<DataTableEx> {
  late List<TrinaColumn> columns;
  late List<TrinaRow> rows;

  _DataTableExState(List<Signature> header, List<List<Data>> rows) {
    columns = List.generate(
      header.length,
      (i) => TrinaColumn(
        title: header[i].name,
        field: header[i].name,
        type: switch (header[i].dataType) {
          DataType.integer => TrinaColumnType.number(format: "#"),
          DataType.float => TrinaColumnType.number(format: "#.####"),
          DataType.logical => TrinaColumnType.boolean(),
          DataType.string => TrinaColumnType.text(),
          DataType.dateTime => TrinaColumnType.dateTime(),
          DataType.none => TrinaColumnType.text(),
          _ => TrinaColumnType.text(),
        },
      ),
    );

    this.rows = List.generate(
      rows.length,
      (rowi) => TrinaRow(
        cells: Map.fromEntries(
          rows[rowi]
              .asMap()
              .map(
                (coli, dat) => MapEntry(
                  header[coli].name,

                  TrinaCell(value: rows[rowi][coli].data),
                ),
              )
              .entries,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return TrinaGrid(
      configuration: TrinaGridConfiguration(
        style: TrinaGridStyleConfig(
          oddRowColor: AppColors.background,
          evenRowColor: AppColors.backgroundPopup,
          activatedColor: AppColors.superlightGreen,
          activatedBorderColor: AppColors.greenCode,
          columnTextStyle: TextStyle(
            fontFamily: "SpaceGrotesk",
            color: AppColors.orange,
            fontWeight: FontWeight.w600,
            fontSize: 18,
          ),
          cellTextStyle: const TextStyle(
            fontFamily: "FiraCode",
            fontSize: 16,
            color: AppColors.darkGreen,
          ),
        ),
        columnSize: TrinaGridColumnSizeConfig(
          autoSizeMode: TrinaAutoSizeMode.scale,
        ),
      ),
      columns: columns,
      rows: rows,
    );
  }
}
