import 'package:flutter/material.dart';
import 'package:flutter/src/widgets/framework.dart';
import 'package:flutter_resizable_container/flutter_resizable_container.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../app/colors.dart';
import '../data/data.dart';

class DataTableWidget extends ConsumerStatefulWidget {
  final List<Signature> header;
  final List<List<Data>> rows;

  const DataTableWidget({required this.header, required this.rows});

  @override
  ConsumerState<ConsumerStatefulWidget> createState() =>
      _DataTableState(header, rows);
}

class _DataTableState extends ConsumerState<DataTableWidget> {
  late List<List<String>> dataXposed;
  late List<ScrollController> scrollControllers;

  _DataTableState(List<Signature> header, List<List<Data>> rows) {
    dataXposed = List.generate(header.length, (i) => [header[i].name]);
    for (List<Data> row in rows) {
      for (int i = 0; i < row.length; i++) {
        dataXposed[i].add(row[i].data.toString());
      }
    }
    scrollControllers = List.generate(header.length, (_) => ScrollController());
    for (int i = 0; i < header.length; i++) {
      scrollControllers[i].addListener(() {
        for (int j = 0; j < header.length; j++) {
          if (i != j) {
            scrollControllers[j].jumpTo(scrollControllers[i].offset);
          }
        }
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    List<ResizableChild> columnWidgets = List.generate(
      widget.header.length,
      (coli) => ResizableChild(
        divider: ResizableDivider(thickness: 2, color: AppColors.disabled),
        size: ResizableSize.ratio(1 / widget.header.length),
        child:
        SingleChildScrollView(
          controller: scrollControllers[coli],
          child: Column(
            children:
                dataXposed[coli]
                    .asMap()
                    .map(
                      (i, val) => MapEntry(
                        i,
                        Container(
                          height: 50,
                          alignment:
                              i == 0 ? Alignment.center : Alignment.centerLeft,
                          padding: const EdgeInsets.symmetric(
                            horizontal: 10,
                            vertical: 6,
                          ),
                          decoration:
                              i == 0
                                  ? BoxDecoration(
                                    color: AppColors.backgroundPopup,
                                  )
                                  : BoxDecoration(
                                    border: Border(
                                      bottom: BorderSide(
                                        color: AppColors.disabled,
                                        width: 2,
                                      ),
                                    ),
                                  ),
                          child: SelectableText(
                            val,
                            style:
                                i == 0
                                    ? TextStyle(
                                      fontFamily: "SpaceGrotesk",
                                      color: switch (widget
                                          .header[coli]
                                          .dataType) {
                                        DataType.integer => AppColors.redCode,
                                        DataType.float => AppColors.greenCode,
                                        DataType.string => AppColors.orange,
                                        _ => AppColors.blue,
                                      },
                                      fontWeight: FontWeight.w600,
                                      fontSize: 18,
                                    )
                                    : const TextStyle(
                                      fontFamily: "FiraCode",
                                      fontSize: 16,
                                      color: AppColors.darkGreen,
                                    ),
                          ),
                        ),
                      ),
                    )
                    .values
                    .toList(),
          ),
        ),
      ),
    );
    return ResizableContainer(
      direction: Axis.horizontal,
      children: columnWidgets,
    );
  }
}
