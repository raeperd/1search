import * as React from 'react'
import {
	type ColumnDef,
	type ColumnFiltersState,
	type SortingState,
	type VisibilityState,
	flexRender,
	getCoreRowModel,
	getFilteredRowModel,
	getPaginationRowModel,
	getSortedRowModel,
	useReactTable,
	type FilterFn
} from '@tanstack/react-table'
import { ArrowUpDown, ChevronDown, Search, Pencil, Trash2 } from 'lucide-react'

import { Button } from '@/components/ui/button'
import {
	DropdownMenu,
	DropdownMenuCheckboxItem,
	DropdownMenuContent,
	DropdownMenuTrigger
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'

export type Bang = {
	s: string // Name
	t: string // Bang trigger
	u: string // URL
	c: string // Category
}

// Custom filter function that checks both bang and name fields
const fuzzyFilter: FilterFn<Bang> = (row, columnId, filterValue: string) => {
	const searchValue = filterValue.toLowerCase()

	// Get values from both name and bang columns
	const name = row.getValue('s') as string
	const bang = row.getValue('t') as string

	// Check if either column contains the search value
	return name.toLowerCase().includes(searchValue) || bang.toLowerCase().includes(searchValue)
}

// Create a function to get columns with or without actions
function getColumns(showActions: boolean): ColumnDef<Bang>[] {
	const baseColumns: ColumnDef<Bang>[] = [
		{
			accessorKey: 's',
			header: ({ column }) => {
				return (
					<Button variant="ghost" onClick={() => column.toggleSorting(column.getIsSorted() === 'asc')}>
						Name
						<ArrowUpDown className="ml-2 h-4 w-4" />
					</Button>
				)
			},
			cell: ({ row }) => <div className="pl-3">{row.getValue('s')}</div>,
			enableHiding: false
		},
		{
			accessorKey: 't',
			header: ({ column }) => {
				return (
					<Button variant="ghost" onClick={() => column.toggleSorting(column.getIsSorted() === 'asc')}>
						Bang
						<ArrowUpDown className="ml-2 h-4 w-4" />
					</Button>
				)
			},
			cell: ({ row }) => <div className="pl-3">!{row.getValue('t')}</div>
		},
		{
			accessorKey: 'u',
			header: ({ column }) => {
				return (
					<Button variant="ghost" onClick={() => column.toggleSorting(column.getIsSorted() === 'asc')}>
						URL
						<ArrowUpDown className="ml-2 h-4 w-4" />
					</Button>
				)
			},
			cell: ({ row }) => {
				const url = row.getValue('u') as string
				const displayUrl = url.replace(/^https?:\/\//, '')
				return (
					<div className="max-w-[300px] truncate" title={url}>
						{displayUrl}
					</div>
				)
			}
		}
	]

	// Add actions column if showActions is true
	if (showActions) {
		baseColumns.push({
			id: 'actions',
			enableHiding: false,
			cell: () => {
				return (
					<div className="flex space-x-2">
						<button
							className="text-blue-600 hover:text-blue-800 dark:text-blue-400 dark:hover:text-blue-300"
							title="Edit"
							onClick={() => alert('Edit functionality would happen here.')}
						>
							<Pencil size={16} />
						</button>
						<button
							className="text-red-600 hover:text-red-800 dark:text-red-400 dark:hover:text-red-300"
							title="Delete"
							onClick={() => {
								if (confirm('Are you sure you want to delete this bang?')) {
									alert('Delete functionality would happen here.')
								}
							}}
						>
							<Trash2 size={16} />
						</button>
					</div>
				)
			}
		})
	}

	return baseColumns
}

interface DataTableDemoProps {
	data?: Bang[]
	showActions?: boolean
}

export function DataTable({ data, showActions = true }: DataTableDemoProps) {
	// If no data is provided, don't render anything
	if (!data || data.length === 0) {
		return null
	}

	const [sorting, setSorting] = React.useState<SortingState>([])
	const [columnFilters, setColumnFilters] = React.useState<ColumnFiltersState>([])
	const [columnVisibility, setColumnVisibility] = React.useState<VisibilityState>({})
	const [globalFilter, setGlobalFilter] = React.useState<string>('')

	// Get columns based on whether actions should be shown
	const columns = getColumns(showActions)

	const table = useReactTable({
		data,
		columns,
		onSortingChange: setSorting,
		onColumnFiltersChange: setColumnFilters,
		getCoreRowModel: getCoreRowModel(),
		getPaginationRowModel: getPaginationRowModel(),
		getSortedRowModel: getSortedRowModel(),
		getFilteredRowModel: getFilteredRowModel(),
		onColumnVisibilityChange: setColumnVisibility,
		onGlobalFilterChange: setGlobalFilter,
		globalFilterFn: fuzzyFilter,
		state: {
			sorting,
			columnFilters,
			columnVisibility,
			globalFilter
		},
		// Set default page size and hide URL column by default
		initialState: {
			pagination: {
				pageSize: 10
			},
			columnVisibility: {
				u: false
			}
		}
	})

	return (
		<div className="w-full">
			<div className="flex items-center py-4">
				<div className="relative max-w-sm">
					<Search className="text-muted-foreground absolute top-2.5 left-2 h-4 w-4" />
					<Input
						placeholder="Search bangs or names..."
						value={globalFilter ?? ''}
						onChange={(event) => setGlobalFilter(event.target.value)}
						className="max-w-sm pl-8"
					/>
				</div>
				<DropdownMenu>
					<DropdownMenuTrigger asChild>
						<Button variant="outline" className="ml-auto">
							Columns <ChevronDown className="ml-2 h-4 w-4" />
						</Button>
					</DropdownMenuTrigger>
					<DropdownMenuContent align="end" className="border bg-white shadow-md dark:bg-gray-800">
						{table
							.getAllColumns()
							.filter((column) => column.getCanHide())
							.map((column) => {
								// Map column ids to readable names
								const columnNames: Record<string, string> = {
									t: 'Bang',
									s: 'Name',
									u: 'URL'
								}

								return (
									<DropdownMenuCheckboxItem
										key={column.id}
										className="capitalize"
										checked={column.getIsVisible()}
										onCheckedChange={(value) => column.toggleVisibility(!!value)}
									>
										{columnNames[column.id] || column.id}
									</DropdownMenuCheckboxItem>
								)
							})}
					</DropdownMenuContent>
				</DropdownMenu>
			</div>
			<div className="rounded-md border">
				<Table>
					<TableHeader>
						{table.getHeaderGroups().map((headerGroup) => (
							<TableRow key={headerGroup.id}>
								{headerGroup.headers.map((header) => {
									return (
										<TableHead key={header.id}>
											{header.isPlaceholder ? null : flexRender(header.column.columnDef.header, header.getContext())}
										</TableHead>
									)
								})}
							</TableRow>
						))}
					</TableHeader>
					<TableBody>
						{table.getRowModel().rows?.length ? (
							table.getRowModel().rows.map((row) => (
								<TableRow key={row.id}>
									{row.getVisibleCells().map((cell) => (
										<TableCell key={cell.id}>{flexRender(cell.column.columnDef.cell, cell.getContext())}</TableCell>
									))}
								</TableRow>
							))
						) : (
							<TableRow>
								<TableCell colSpan={columns.length} className="h-24 text-center">
									No results.
								</TableCell>
							</TableRow>
						)}
					</TableBody>
				</Table>
			</div>
			<div className="flex items-center justify-between py-4">
				<div className="text-sm text-gray-500 dark:text-gray-400">
					{(() => {
						const totalRows = table.getFilteredRowModel().rows.length
						const pageIndex = table.getState().pagination.pageIndex
						const pageSize = table.getState().pagination.pageSize
						const firstRow = pageIndex * pageSize + 1
						const lastRow = Math.min((pageIndex + 1) * pageSize, totalRows)

						return `Showing ${firstRow}-${lastRow} of ${totalRows} bangs`
					})()}
				</div>
				<div className="space-x-2">
					<Button
						variant="outline"
						size="sm"
						onClick={() => table.previousPage()}
						disabled={!table.getCanPreviousPage()}
					>
						Previous
					</Button>
					<Button variant="outline" size="sm" onClick={() => table.nextPage()} disabled={!table.getCanNextPage()}>
						Next
					</Button>
				</div>
			</div>
		</div>
	)
}
